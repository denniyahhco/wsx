//! The divergence check (DIV-01): how the workspace branch differs from the
//! integration branch, judged against the manifest.
//!
//! The check reads the repository model first (`model::resolve`, which
//! refuses replace refs before any object is read), then the tree diff
//! between the two tips that model recorded. It never reads HEAD, the index
//! or the working tree (D-02), and it writes nothing. `evaluate` is pure:
//! every judgement is made over the model and the diff, so a ref that moves
//! during a run cannot mix two tips.

pub mod hooks;
pub mod report;
pub mod staleness;

pub use hooks::HookStatus;
pub use staleness::Staleness;

use std::collections::BTreeSet;
use std::time::SystemTime;

use crate::git::{
    ChangeKind, Git, MODE_SYMLINK, ObjectId, Repo, TreeChange, c_quote, epoch_seconds,
};
use crate::model::manifest::{Entry, EntryKind, covers, encode_path};
use crate::model::{self, Model, RepoModel};

/// What one check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// Whether local config names the workspace branch (D-15); otherwise it
    /// was inferred.
    pub configured: bool,
    /// The workspace branch's short name.
    pub workspace_branch: Vec<u8>,
    /// The workspace tip the check compared.
    pub workspace_tip: ObjectId,
    /// The integration branch and the tip the check compared.
    pub integration: model::Integration,
    /// How stale the integration ref is (D-12); never a problem (D-13).
    pub staleness: Staleness,
    /// Whether the workspace tip contains the integration tip. When it does
    /// not, a difference may be integration's own change, which syncing
    /// removes (D-01). Read only when a path is undeclared, and `true` when
    /// the read fails, since it only adds guidance and never fails the run.
    pub integration_merged: bool,
    /// What the check made of `core.hooksPath` (D-03).
    pub hooks: HookStatus,
    /// Every problem found, in D-05's order.
    pub problems: Vec<Problem>,
}

/// One difference the manifest does not declare, or one declaration that
/// no longer matches the branches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// What is wrong.
    pub kind: ProblemKind,
    /// The path it concerns, raw bytes from the tree root.
    pub path: Vec<u8>,
    /// More about the problem, for the kinds that carry it.
    pub detail: Option<String>,
}

/// The kinds of problem the check reports, in D-11's order, which is the
/// order D-05 sorts ties in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProblemKind {
    /// A path only the workspace branch has, which no `only` entry covers.
    UndeclaredAdded,
    /// A shared path the workspace branch changes, which no `modified`
    /// entry names.
    UndeclaredModified,
    /// A shared path the workspace branch deletes, which no `modified`
    /// entry names.
    UndeclaredDeleted,
    /// An `only` entry whose path the integration branch carries.
    StaleOnly,
    /// A `modified` entry that covers no difference between the branches.
    StaleModified,
    /// An entry a built-in personal path already covers.
    RedundantBuiltin,
    /// A file under the hooks directory not committed executable, or a
    /// symlink there that does not resolve to one (DIV-03).
    HookNotExecutable,
}

impl ProblemKind {
    /// The kind's name as the JSON output writes it (D-11).
    pub fn name(self) -> &'static str {
        match self {
            ProblemKind::UndeclaredAdded => "undeclared_added",
            ProblemKind::UndeclaredModified => "undeclared_modified",
            ProblemKind::UndeclaredDeleted => "undeclared_deleted",
            ProblemKind::StaleOnly => "stale_only",
            ProblemKind::StaleModified => "stale_modified",
            ProblemKind::RedundantBuiltin => "redundant_builtin",
            ProblemKind::HookNotExecutable => "hook_not_executable",
        }
    }

    /// The kind's group in D-05's order: undeclared paths, stale
    /// declarations, then hook modes.
    fn group(self) -> u8 {
        match self {
            ProblemKind::UndeclaredAdded
            | ProblemKind::UndeclaredModified
            | ProblemKind::UndeclaredDeleted => 0,
            ProblemKind::StaleOnly | ProblemKind::StaleModified | ProblemKind::RedundantBuiltin => {
                1
            }
            ProblemKind::HookNotExecutable => 2,
        }
    }
}

/// Runs the check in `repo`: resolves the model, then judges it with
/// `run_on`. The model is resolved before any other read, so its replace-ref
/// guard stands for the reads by id after it (D-22): the tree reads' git
/// children also run with `--no-replace-objects`, so a replace ref made after
/// the guard changes nothing they read; gix's diff keeps the map it loaded at
/// open.
pub fn run(repo: &Repo, git: &Git) -> Result<Report, model::Error> {
    let resolved = model::resolve(repo, git)?;
    let configured = matches!(resolved, RepoModel::Configured(_));
    let model = resolved.require()?;
    run_on(repo, git, configured, &model)
}

/// The check's judgement of `model`, which the caller resolved in `repo`
/// before any other read; `configured` is whether local config names its
/// workspace branch. Reads the tree diff from the integration tip to the
/// workspace tip and evaluates it, then reads how stale the integration ref
/// is, which never fails the run (D-13). It resolves nothing, so a command
/// that reports more than the check describes one pair of tips.
pub(crate) fn run_on(
    repo: &Repo,
    git: &Git,
    configured: bool,
    model: &Model,
) -> Result<Report, model::Error> {
    // From the integration tip, so `Added` is a workspace-only path (D-01).
    let changes = repo
        .tree_diff(&model.integration.tip, &model.workspace_tip)
        .map_err(|err| trees_missing(repo, git, model, err))?;
    let carried = carried_only_paths(repo, git, model)?;
    let mut problems = evaluate(model, &changes, &carried);
    let (hooks, hook_problems) = check_hooks(repo, git, model)?;
    problems.extend(hook_problems);
    // One clock reading, as whole unix seconds, for every age of the run.
    let now = epoch_seconds(SystemTime::now());
    let staleness = staleness::read(repo, git, &model.integration.full_ref, now);
    let undeclared = problems.iter().any(|problem| problem.kind.group() == 0);
    let integration_merged = !undeclared
        || repo
            .is_ancestor(git, &model.integration.tip, &model.workspace_tip)
            .unwrap_or(true);
    Ok(Report {
        configured,
        workspace_branch: model.workspace_branch.clone(),
        workspace_tip: model.workspace_tip.clone(),
        integration: model.integration.clone(),
        staleness,
        integration_merged,
        hooks,
        problems,
    })
}

/// `err`, the failure of the tree read, as the refusal of a partial clone that
/// does not hold a tree (D-39, issue #142) when that is what it is, with the
/// ref whose tree is not there for the command that fetches the trees: the
/// workspace branch's when the integration tip's trees are all here, else the
/// integration ref, after whose trees a second run names the other when it
/// lacks one too. Else `err` as it is. Whether an object is missing is asked
/// of git with no fetch, and when that question fails `err` stands.
fn trees_missing(
    repo: &Repo,
    git: &Git,
    model: &Model,
    err: crate::git::Error,
) -> crate::git::Error {
    match repo.lacks_object_in_partial_clone(git, &err) {
        Ok(true) => crate::git::Error::PartialCloneTreesMissing {
            full_ref: match repo.list_tree(git, &model.integration.tip) {
                Ok(_) => crate::sync::branch_ref(&model.workspace_branch),
                Err(_) => model.integration.full_ref.clone(),
            },
            detail: format!("{err:#}"),
        },
        Ok(false) | Err(_) => err,
    }
}

/// The `only` paths no built-in covers that the integration tip's tree
/// holds, as any entry type and whether or not its object is here (ER-18): one
/// lookup for all the distinct paths, and none when there is no such path. Each path is a NUL-framed request, never
/// a pathspec (T-05-13). `wsx check` and `wsx init`'s preview, which
/// judges a proposed manifest by the same rule, both call it.
pub(crate) fn carried_only_paths(
    repo: &Repo,
    git: &Git,
    model: &Model,
) -> Result<BTreeSet<Vec<u8>>, model::Error> {
    let builtins = model.builtins();
    let paths: BTreeSet<&[u8]> = model
        .manifest
        .entries
        .iter()
        .filter(|entry| entry.kind == EntryKind::Only)
        .map(|entry| entry.path.as_slice())
        .filter(|path| !builtins.iter().any(|builtin| covers(builtin, path)))
        .collect();
    if paths.is_empty() {
        return Ok(BTreeSet::new());
    }
    let paths: Vec<&[u8]> = paths.into_iter().collect();
    let found = repo
        .lookup_paths(git, &model.integration.tip, &paths)
        .map_err(|err| trees_missing(repo, git, model, err))?;
    Ok(paths
        .into_iter()
        .zip(found)
        .filter_map(|(path, entry)| entry.map(|_| path.to_vec()))
        .collect())
}

/// What the check makes of git's effective `core.hooksPath`, and the hook
/// problems under it, sorted by path (D-03). An unset value or one that does
/// not normalise reads nothing more; otherwise one listing of the workspace
/// tip's tree, and one blob read for the link text of every symlink in it
/// when the directory is there and the listing holds one. A link text the
/// object store lacks is left out, so only a hook whose resolution needs it
/// is a problem. `wsx check` and `wsx init`'s preview, which reports the
/// hooks as information only, both call it.
pub(crate) fn check_hooks(
    repo: &Repo,
    git: &Git,
    model: &Model,
) -> Result<(HookStatus, Vec<Problem>), model::Error> {
    let Some(value) = repo.hooks_path(git)? else {
        return Ok((HookStatus::NotSet, Vec::new()));
    };
    let dir = match hooks::normalise(&value) {
        Ok(dir) => dir,
        Err(status) => return Ok((status, Vec::new())),
    };
    let listing = repo
        .list_tree(git, &model.workspace_tip)
        .map_err(|err| trees_missing(repo, git, model, err))?;
    let status = hooks::at_tip(&value, dir, &listing, &model.workspace_branch);
    let HookStatus::Checked { dir } = &status else {
        return Ok((status, Vec::new()));
    };
    let links: Vec<ObjectId> = listing
        .iter()
        .filter(|entry| entry.mode == MODE_SYMLINK)
        .map(|entry| entry.id.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let texts = repo.read_blobs(git, &links)?;
    let targets = links
        .into_iter()
        .zip(texts)
        .filter_map(|(id, text)| text.map(|text| (id, text)))
        .collect();
    let problems = hooks::evaluate_hooks(dir, &listing, &targets);
    Ok((status, problems))
}

/// The problems in `changes`, the diff from the integration tip to the
/// workspace tip, judged against `model`'s built-ins and manifest; `carried`
/// holds the `only` paths the integration tip's tree has. Every problem of
/// the run, in D-05's order.
pub fn evaluate(
    model: &Model,
    changes: &[TreeChange],
    carried: &BTreeSet<Vec<u8>>,
) -> Vec<Problem> {
    let builtins = model.builtins();
    let mut problems: Vec<Problem> = unclassified_additions(model, changes)
        .into_iter()
        .map(|path| Problem {
            kind: ProblemKind::UndeclaredAdded,
            path,
            detail: None,
        })
        .collect();
    for change in changes {
        if builtins.iter().any(|builtin| covers(builtin, &change.path)) {
            continue;
        }
        if let Some(kind) = undeclared(model, change) {
            problems.push(Problem {
                kind,
                path: change.path.clone(),
                detail: None,
            });
        }
    }
    problems.extend(
        distinct_entries(&model.manifest.entries)
            .into_iter()
            .filter_map(|entry| judge_entry(entry, &builtins, changes, carried)),
    );
    problems
        .sort_by(|a, b| (a.kind.group(), &a.path, a.kind).cmp(&(b.kind.group(), &b.path, b.kind)));
    problems
}

/// The paths `changes` adds that nothing classifies, in diff order: an
/// added path no built-in covers needs an `only` or a `shared` entry
/// covering it (D-14). `wsx check` reports each as `undeclared_added`, and
/// the cut's Gate A refuses on them (D-12), so both judge additions by this
/// one rule.
pub(crate) fn unclassified_additions(model: &Model, changes: &[TreeChange]) -> Vec<Vec<u8>> {
    let builtins = model.builtins();
    changes
        .iter()
        .filter(|change| matches!(change.kind, ChangeKind::Added))
        .filter(|change| !builtins.iter().any(|builtin| covers(builtin, &change.path)))
        .filter(|change| !declared_only(model, &change.path) && !model.is_shared(&change.path))
        .map(|change| change.path.clone())
        .collect()
}

/// The kind of problem a modified, retyped or deleted `change` is when no
/// `modified` entry equal to its path declares it. An added path is judged
/// by `unclassified_additions` alone.
fn undeclared(model: &Model, change: &TreeChange) -> Option<ProblemKind> {
    match change.kind {
        ChangeKind::Added => None,
        ChangeKind::Modified | ChangeKind::TypeChanged => {
            (!declared_modified(model, &change.path)).then_some(ProblemKind::UndeclaredModified)
        }
        ChangeKind::Deleted => {
            (!declared_modified(model, &change.path)).then_some(ProblemKind::UndeclaredDeleted)
        }
    }
}

/// `entries` with each exact duplicate (same kind, same path) dropped, the
/// first kept. Each kind is its own key, so a `shared` and a `modified`
/// entry of one path are both judged.
fn distinct_entries(entries: &[Entry]) -> Vec<&Entry> {
    let mut seen = BTreeSet::new();
    entries
        .iter()
        .filter(|entry| seen.insert((&entry.kind, entry.path.as_slice())))
        .collect()
}

/// The problem with `entry`, if any: redundant when a built-in covers it,
/// and then nothing else; otherwise a stale `only` entry is one whose path
/// is `carried`, a stale `modified` entry one that covers no change. A
/// `shared` entry is a standing authorization and is never stale (DIV-02 as
/// settled in 10-01).
fn judge_entry(
    entry: &Entry,
    builtins: &[&[u8]],
    changes: &[TreeChange],
    carried: &BTreeSet<Vec<u8>>,
) -> Option<Problem> {
    if let Some(builtin) = builtins.iter().find(|builtin| covers(builtin, &entry.path)) {
        return Some(Problem {
            kind: ProblemKind::RedundantBuiltin,
            path: entry.path.clone(),
            detail: Some(redundant_detail(entry, builtin)),
        });
    }
    let stale = match entry.kind {
        EntryKind::Only => carried
            .contains(&entry.path)
            .then_some(ProblemKind::StaleOnly),
        EntryKind::Modified => (!changes
            .iter()
            .any(|change| covers(&entry.path, &change.path)))
        .then_some(ProblemKind::StaleModified),
        EntryKind::Shared => None,
    };
    stale.map(|kind| Problem {
        kind,
        path: entry.path.clone(),
        detail: None,
    })
}

/// The detail of a redundant `entry` that `builtin` covers.
fn redundant_detail(entry: &Entry, builtin: &[u8]) -> String {
    let word = match entry.kind {
        EntryKind::Only => "only",
        EntryKind::Modified => "modified",
        EntryKind::Shared => "shared",
    };
    format!(
        "{word} {} is already personal as the built-in {}",
        String::from_utf8_lossy(&encode_path(&entry.path)),
        String::from_utf8_lossy(&c_quote(builtin))
    )
}

/// Whether a `modified` entry of `model`'s manifest names exactly `path`.
fn declared_modified(model: &Model, path: &[u8]) -> bool {
    model
        .manifest
        .entries
        .iter()
        .any(|entry| entry.kind == EntryKind::Modified && entry.path == path)
}

/// Whether an `only` entry of `model`'s manifest covers `path`.
fn declared_only(model: &Model, path: &[u8]) -> bool {
    model
        .manifest
        .entries
        .iter()
        .any(|entry| entry.kind == EntryKind::Only && covers(&entry.path, path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::testing::{self, Scratch};
    use crate::model::Integration;
    use crate::model::manifest::{Entry, Manifest};

    /// A model with `worktree_dir` and one `only` entry per path in `only`.
    fn model_with(worktree_dir: &[u8], only: &[&[u8]]) -> Model {
        let entries: Vec<(EntryKind, &[u8])> =
            only.iter().map(|path| (EntryKind::Only, *path)).collect();
        model_of(worktree_dir, &entries)
    }

    /// A model with `worktree_dir` and one manifest entry per item of
    /// `entries`, in order.
    fn model_of(worktree_dir: &[u8], entries: &[(EntryKind, &[u8])]) -> Model {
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
            worktree_dir: worktree_dir.to_vec(),
            manifest: Manifest {
                entries: entries
                    .iter()
                    .enumerate()
                    .map(|(index, (kind, path))| Entry {
                        kind: kind.clone(),
                        path: path.to_vec(),
                        line: index + 1,
                        text: [kind_word(kind), b" ", path].concat(),
                    })
                    .collect(),
            },
        }
    }

    /// The keyword a manifest line of `kind` starts with.
    fn kind_word(kind: &EntryKind) -> &'static [u8] {
        match kind {
            EntryKind::Only => b"only",
            EntryKind::Modified => b"modified",
            EntryKind::Shared => b"shared",
        }
    }

    /// An `Added` change at `path`.
    fn added(path: &[u8]) -> TreeChange {
        change(ChangeKind::Added, path)
    }

    /// A change of `kind` at `path`.
    fn change(kind: ChangeKind, path: &[u8]) -> TreeChange {
        TreeChange {
            kind,
            path: path.to_vec(),
        }
    }

    /// No carried `only` path.
    fn none() -> BTreeSet<Vec<u8>> {
        BTreeSet::new()
    }

    /// The carried set holding `paths`.
    fn carrying(paths: &[&[u8]]) -> BTreeSet<Vec<u8>> {
        paths.iter().map(|path| path.to_vec()).collect()
    }

    /// The kinds and paths `evaluate` finds in `changes` against a model
    /// with the worktree directory `.worktrees` and `entries`.
    fn judge(
        entries: &[(EntryKind, &[u8])],
        changes: &[TreeChange],
        carried: &BTreeSet<Vec<u8>>,
    ) -> Vec<(&'static str, Vec<u8>)> {
        found(&evaluate(
            &model_of(b".worktrees", entries),
            changes,
            carried,
        ))
    }

    /// The kinds and paths of `problems`.
    fn found(problems: &[Problem]) -> Vec<(&'static str, Vec<u8>)> {
        problems
            .iter()
            .map(|problem| (problem.kind.name(), problem.path.clone()))
            .collect()
    }

    /// A path under the worktree directory is a built-in personal path, so
    /// adding it is no problem; under another worktree directory the same
    /// path is undeclared (control).
    #[test]
    fn added_path_under_a_builtin_is_not_a_problem() {
        let changes = [added(b".worktrees/x")];
        assert_eq!(
            found(&evaluate(
                &model_with(b".worktrees", &[]),
                &changes,
                &none()
            )),
            []
        );
        assert_eq!(
            found(&evaluate(&model_with(b".other", &[]), &changes, &none())),
            [("undeclared_added", b".worktrees/x".to_vec())]
        );
    }

    /// An added path is declared by an `only` entry that covers it, and
    /// `covers` is literal: `notesX` does not cover `notes/a`.
    #[test]
    fn added_path_is_declared_only_by_a_covering_only_entry() {
        let changes = [added(b"notes/a")];
        assert_eq!(
            found(&evaluate(
                &model_with(b".worktrees", &[b"notes"]),
                &changes,
                &none()
            )),
            []
        );
        assert_eq!(
            found(&evaluate(
                &model_with(b".worktrees", &[b"notesX"]),
                &changes,
                &none()
            )),
            [("undeclared_added", b"notes/a".to_vec())]
        );
    }

    /// Problems come out in path-byte order, whatever order the changes
    /// arrive in: `A` < `a` < `b` < `\xFF`.
    #[test]
    fn problems_are_sorted_by_path_bytes() {
        let changes = [added(b"b"), added(b"a"), added(b"\xFF"), added(b"A")];
        let paths: Vec<Vec<u8>> = evaluate(&model_with(b".worktrees", &[]), &changes, &none())
            .into_iter()
            .map(|problem| problem.path)
            .collect();
        assert_eq!(
            paths,
            [
                b"A".to_vec(),
                b"a".to_vec(),
                b"b".to_vec(),
                b"\xFF".to_vec()
            ]
        );
    }

    /// A modified shared file is declared only by a `modified` entry equal
    /// to its path: not by a prefix of it (`READ`, itself then stale) and
    /// not by an `only` entry.
    #[test]
    fn modified_shared_file_must_be_declared_exactly() {
        let changes = [change(ChangeKind::Modified, b"README.md")];
        assert_eq!(
            judge(&[], &changes, &none()),
            [("undeclared_modified", b"README.md".to_vec())]
        );
        assert_eq!(
            judge(&[(EntryKind::Modified, b"README.md")], &changes, &none()),
            []
        );
        assert_eq!(
            judge(&[(EntryKind::Modified, b"READ")], &changes, &none()),
            [
                ("undeclared_modified", b"README.md".to_vec()),
                ("stale_modified", b"READ".to_vec())
            ]
        );
        assert_eq!(
            judge(&[(EntryKind::Only, b"README.md")], &changes, &none()),
            [("undeclared_modified", b"README.md".to_vec())]
        );
    }

    /// An added path is declared by a `shared` entry that covers it (D-14);
    /// an `only` entry elsewhere leaves it undeclared (control).
    #[test]
    fn shared_covers_an_added_path() {
        let changes = [added(b"src/n")];
        assert_eq!(judge(&[(EntryKind::Shared, b"src")], &changes, &none()), []);
        assert_eq!(
            judge(&[(EntryKind::Only, b"notes")], &changes, &none()),
            [("undeclared_added", b"src/n".to_vec())]
        );
    }

    /// Of an added built-in path, an `only`-covered one, a `shared`-covered
    /// one and one nothing covers, plus a modified path, only the uncovered
    /// addition is unclassified (D-12, D-14).
    #[test]
    fn unclassified_additions_skip_personal_only_and_shared() {
        let model = model_of(
            b".planning",
            &[(EntryKind::Only, b"notes"), (EntryKind::Shared, b"src")],
        );
        let changes = [
            added(b".planning/x"),
            added(b"notes/x"),
            added(b"src/x"),
            added(b"tools/x"),
            change(ChangeKind::Modified, b"README.md"),
        ];
        assert_eq!(
            unclassified_additions(&model, &changes),
            [b"tools/x".to_vec()]
        );
    }

    /// A `shared` and a `modified` entry for one path are judged apart, in
    /// either order: the `modified` one is stale when nothing changed, and
    /// the `shared` one is never stale (DIV-02 as settled in 10-01).
    #[test]
    fn shared_and_modified_entries_of_one_path_are_judged_apart() {
        let stale = [("stale_modified", b"README.md".to_vec())];
        assert_eq!(
            judge(
                &[
                    (EntryKind::Modified, b"README.md"),
                    (EntryKind::Shared, b"README.md")
                ],
                &[],
                &none()
            ),
            stale
        );
        assert_eq!(
            judge(
                &[
                    (EntryKind::Shared, b"README.md"),
                    (EntryKind::Modified, b"README.md")
                ],
                &[],
                &none()
            ),
            stale
        );
    }

    /// A `shared` entry a built-in covers is redundant, its detail naming
    /// the `shared` line.
    #[test]
    fn shared_entry_under_a_builtin_is_redundant() {
        let problems = evaluate(
            &model_of(b".worktrees", &[(EntryKind::Shared, b".wsx.conf")]),
            &[],
            &none(),
        );
        assert_eq!(
            found(&problems),
            [("redundant_builtin", b".wsx.conf".to_vec())]
        );
        let detail = problems[0].detail.as_deref().unwrap_or_default();
        assert!(detail.starts_with("shared .wsx.conf"), "detail: {detail:?}");
    }

    /// A type change (a file become a symlink, say) is a modification.
    #[test]
    fn type_change_is_an_undeclared_modification() {
        let changes = [change(ChangeKind::TypeChanged, b"x")];
        assert_eq!(
            judge(&[], &changes, &none()),
            [("undeclared_modified", b"x".to_vec())]
        );
        assert_eq!(judge(&[(EntryKind::Modified, b"x")], &changes, &none()), []);
    }

    /// A deleted shared file is declared by a `modified` entry equal to its
    /// path.
    #[test]
    fn deleted_shared_file_must_be_declared_modified() {
        let changes = [change(ChangeKind::Deleted, b"src/a.txt")];
        assert_eq!(
            judge(&[], &changes, &none()),
            [("undeclared_deleted", b"src/a.txt".to_vec())]
        );
        assert_eq!(
            judge(&[(EntryKind::Modified, b"src/a.txt")], &changes, &none()),
            []
        );
    }

    /// A change under a built-in personal path is never a problem; under
    /// another worktree directory the same deletion is undeclared (control).
    #[test]
    fn change_under_a_builtin_is_never_a_problem() {
        let changes = [
            change(ChangeKind::Modified, b".wsx.conf"),
            change(ChangeKind::Deleted, b".worktrees/x"),
        ];
        assert_eq!(judge(&[], &changes, &none()), []);
        assert_eq!(
            found(&evaluate(&model_of(b".other", &[]), &changes, &none())),
            [("undeclared_deleted", b".worktrees/x".to_vec())]
        );
    }

    /// An `only` entry whose path the integration tip carries is stale.
    #[test]
    fn only_entry_the_integration_branch_carries_is_stale() {
        let entries = [(EntryKind::Only, &b"shared"[..])];
        assert_eq!(
            judge(&entries, &[], &carrying(&[b"shared"])),
            [("stale_only", b"shared".to_vec())]
        );
        assert_eq!(judge(&entries, &[], &none()), []);
    }

    /// A `modified` entry that covers no change is stale.
    #[test]
    fn modified_entry_that_no_longer_differs_is_stale() {
        let entries = [(EntryKind::Modified, &b"README.md"[..])];
        assert_eq!(
            judge(&entries, &[], &none()),
            [("stale_modified", b"README.md".to_vec())]
        );
        assert_eq!(
            judge(
                &entries,
                &[change(ChangeKind::Modified, b"README.md")],
                &none()
            ),
            []
        );
    }

    /// `modified docs` declares `docs` alone, as the oracle's `grep -Fxq`,
    /// but covers a change below it, as the oracle's pathspec: the change
    /// is undeclared and the entry is not stale.
    #[test]
    fn modified_entry_declares_its_own_path_and_covers_below_it() {
        assert_eq!(
            judge(
                &[(EntryKind::Modified, b"docs")],
                &[change(ChangeKind::Modified, b"docs/a")],
                &none()
            ),
            [("undeclared_modified", b"docs/a".to_vec())]
        );
    }

    /// An entry a built-in covers is redundant and gets no stale check,
    /// although the `only` path is carried and the `modified` path is
    /// unchanged.
    #[test]
    fn declaration_under_a_builtin_is_redundant_and_nothing_else() {
        let model = model_of(
            b".worktrees",
            &[
                (EntryKind::Only, b".worktrees/x"),
                (EntryKind::Modified, b".wsx.conf"),
            ],
        );
        assert_eq!(
            evaluate(&model, &[], &carrying(&[b".worktrees/x"])),
            [
                Problem {
                    kind: ProblemKind::RedundantBuiltin,
                    path: b".worktrees/x".to_vec(),
                    detail: Some(
                        "only .worktrees/x is already personal as the built-in .worktrees"
                            .to_owned()
                    ),
                },
                Problem {
                    kind: ProblemKind::RedundantBuiltin,
                    path: b".wsx.conf".to_vec(),
                    detail: Some(
                        "modified .wsx.conf is already personal as the built-in .wsx.conf"
                            .to_owned()
                    ),
                },
            ]
        );
    }

    /// An exact duplicate declaration is judged once; a different path is
    /// still judged on its own (control).
    #[test]
    fn exact_duplicate_declarations_report_once() {
        let twice = [
            (EntryKind::Modified, &b"README.md"[..]),
            (EntryKind::Modified, &b"README.md"[..]),
        ];
        assert_eq!(
            judge(&twice, &[], &none()),
            [("stale_modified", b"README.md".to_vec())]
        );
        let distinct = [
            (EntryKind::Modified, &b"README.md"[..]),
            (EntryKind::Modified, &b"README"[..]),
        ];
        assert_eq!(
            judge(&distinct, &[], &none()),
            [
                ("stale_modified", b"README".to_vec()),
                ("stale_modified", b"README.md".to_vec())
            ]
        );
    }

    /// Undeclared changes come before stale declarations, each group in
    /// path-byte order, whatever order the changes and entries arrive in.
    #[test]
    fn problems_are_grouped_then_sorted() {
        let entries = [
            (EntryKind::Only, &b"a"[..]),
            (EntryKind::Only, &b".worktrees/z"[..]),
        ];
        let changes = [added(b"b"), change(ChangeKind::Modified, b"a")];
        assert_eq!(
            judge(&entries, &changes, &carrying(&[b"a"])),
            [
                ("undeclared_modified", b"a".to_vec()),
                ("undeclared_added", b"b".to_vec()),
                ("redundant_builtin", b".worktrees/z".to_vec()),
                ("stale_only", b"a".to_vec())
            ]
        );
    }

    #[test]
    fn workspace_branch_equal_to_the_integration_branch_fails_the_check() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("check-workspace-is-integration").expect("create scratch");
        let work = testing::develop_as_workspace(&scratch).unwrap_or_else(|err| panic!("{err}"));
        let repo = Repo::discover(&work).expect("discover the fixture");
        let env = testing::scratch_env_of(&work).unwrap_or_else(|err| panic!("{err}"));
        let git = Git::for_repo(env, &repo);
        match run(&repo, &git) {
            Err(err) => assert_eq!(
                crate::exit::classify(&err).kind,
                "workspace_is_integration",
                "{err}"
            ),
            Ok(report) => panic!("check: expected Err(workspace_is_integration), got {report:?}"),
        }
    }
}
