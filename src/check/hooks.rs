//! The hook-mode rule (DIV-03, D-03): every file git runs as a hook from its
//! effective `core.hooksPath` must be committed executable in the workspace
//! tip's tree. git runs only a file directly in that directory whose name is a
//! hook name, so helper files, `*.sample`, files in subdirectories and gitlinks
//! are not judged (owner, 2026-12-10, issue #68).
//!
//! git runs only executable hooks, and a checkout with `core.fileMode=false`
//! records a new file as 100644, so a hook committed that way never runs on a
//! fresh clone however it looks on disk. The modes therefore come from the
//! commit's tree listing, never the index or the working tree. Paths outside
//! the hooks directory, `scripts/*.sh` among them, are not judged.
//!
//! A 120000 entry passes when its target resolves, inside the committed tree,
//! to a 100755 blob. Resolution walks the target as the kernel walks a path:
//! component by component from the link's parent, `..` popping what has been
//! resolved, and any component that is itself a symlink, a directory link in
//! the middle of the path included, has its own target spliced in from that
//! link's parent. Every link followed counts against one budget of
//! `SYMLINK_HOPS`, so a loop through file or directory links ends. Leaving the
//! root, an absolute target, an untracked or non-directory component, or an
//! exhausted budget fails, naming the hook; nothing unresolved passes.

use std::collections::{BTreeMap, VecDeque};

use super::{Problem, ProblemKind};
use crate::git::{
    ListedEntry, MODE_EXECUTABLE, MODE_GITLINK, MODE_SYMLINK, MODE_TREE, ObjectId, c_quote,
};
use crate::model::manifest::normalize_path;

/// The names git runs as hooks, from githooks(5) for git 2.56.1. A file in the
/// hooks directory with any other name is never run, so it is not judged.
const GIT_HOOK_NAMES: &[&[u8]] = &[
    b"applypatch-msg",
    b"pre-applypatch",
    b"post-applypatch",
    b"pre-commit",
    b"pre-merge-commit",
    b"prepare-commit-msg",
    b"commit-msg",
    b"post-commit",
    b"pre-rebase",
    b"post-checkout",
    b"post-merge",
    b"pre-push",
    b"pre-receive",
    b"update",
    b"proc-receive",
    b"post-receive",
    b"post-update",
    b"reference-transaction",
    b"push-to-checkout",
    b"pre-auto-gc",
    b"post-rewrite",
    b"sendemail-validate",
    b"fsmonitor-watchman",
    b"p4-changelist",
    b"p4-prepare-changelist",
    b"p4-post-changelist",
    b"p4-pre-submit",
    b"post-index-change",
];

/// The most symlinks one resolution follows, Linux's `MAXSYMLINKS`.
pub const SYMLINK_HOPS: usize = 40;

/// Why an absolute `core.hooksPath` is not checked.
const ABSOLUTE_REASON: &str = "it is an absolute path, outside the commits wsx reads";

/// Why a relative `core.hooksPath` that names no tree path is not checked.
const OUTSIDE_REASON: &str = "it is not a relative path inside the repository";

/// What the check made of `core.hooksPath`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HookStatus {
    /// git has no value for it.
    NotSet,
    /// A value wsx does not check, and why.
    NotChecked {
        /// The value as git gave it, raw bytes.
        value: Vec<u8>,
        /// Why it is not checked.
        reason: String,
    },
    /// The directory, from the tree root, whose hooks were judged.
    Checked {
        /// The normalised directory path.
        dir: Vec<u8>,
    },
}

/// The tree directory `value`, git's `core.hooksPath`, names, or why it is not
/// checked: an absolute value is outside every commit; otherwise one leading
/// `./` is dropped and the rest must be a path `normalize_path` accepts (one
/// trailing `/` stripped; empty, dot, dot-dot and empty components refused).
pub fn normalise(value: &[u8]) -> Result<Vec<u8>, HookStatus> {
    let not_checked = |reason: &str| HookStatus::NotChecked {
        value: value.to_vec(),
        reason: reason.to_owned(),
    };
    if value.starts_with(b"/") {
        return Err(not_checked(ABSOLUTE_REASON));
    }
    let relative = value.strip_prefix(b"./").unwrap_or(value);
    normalize_path(relative).map_err(|_| not_checked(OUTSIDE_REASON))
}

/// `Checked` when `listing`, the tree at the tip of `branch`, holds a
/// directory at `dir`, the normalised `value`; otherwise not checked, naming
/// both.
pub fn at_tip(value: &[u8], dir: Vec<u8>, listing: &[ListedEntry], branch: &[u8]) -> HookStatus {
    if listing
        .iter()
        .any(|entry| entry.mode == MODE_TREE && entry.path == dir)
    {
        return HookStatus::Checked { dir };
    }
    HookStatus::NotChecked {
        value: value.to_vec(),
        reason: format!(
            "{} is not a directory at the tip of {}",
            quoted(&dir),
            quoted(branch)
        ),
    }
}

/// The hook problems under `dir` in `listing`, a whole-tree listing, sorted by
/// path bytes. `targets` holds the link text of every symlink in the listing
/// by its id. A hook is an entry directly in `dir` named in `GIT_HOOK_NAMES`
/// that is neither a directory nor a gitlink: 100755 passes, a symlink passes when it resolves to a 100755 blob,
/// anything else is a problem.
pub fn evaluate_hooks(
    dir: &[u8],
    listing: &[ListedEntry],
    targets: &BTreeMap<ObjectId, Vec<u8>>,
) -> Vec<Problem> {
    let index: BTreeMap<&[u8], &ListedEntry> = listing
        .iter()
        .map(|entry| (entry.path.as_slice(), entry))
        .collect();
    let mut problems: Vec<Problem> = listing
        .iter()
        .filter(|entry| {
            entry.mode != MODE_TREE && entry.mode != MODE_GITLINK && is_hook(dir, &entry.path)
        })
        .filter_map(|entry| {
            judge(entry, &index, targets).map(|detail| Problem {
                kind: ProblemKind::HookNotExecutable,
                path: entry.path.clone(),
                detail: Some(detail),
            })
        })
        .collect();
    problems.sort_by(|a, b| a.path.cmp(&b.path));
    problems
}

/// Whether `path` is directly in the directory `dir` and named as a hook git
/// runs.
fn is_hook(dir: &[u8], path: &[u8]) -> bool {
    path.strip_prefix(dir)
        .and_then(|rest| rest.strip_prefix(b"/"))
        .is_some_and(|name| GIT_HOOK_NAMES.contains(&name))
}

/// What is wrong with the hook `entry`, or `None` when it passes.
fn judge(
    entry: &ListedEntry,
    index: &BTreeMap<&[u8], &ListedEntry>,
    targets: &BTreeMap<ObjectId, Vec<u8>>,
) -> Option<String> {
    match entry.mode {
        MODE_EXECUTABLE => None,
        MODE_SYMLINK => resolve(entry, index, targets).err().map(|reason| {
            format!("a symlink that does not resolve to a tracked executable: {reason}")
        }),
        mode => Some(format!("committed {mode:06o}; commit it with mode 100755")),
    }
}

/// A path component still to walk, and the link text it came from.
type Pending<'a> = (&'a [u8], &'a [u8]);

/// Resolves the symlink `link` inside the tree `index` holds: `Ok` when it
/// reaches a 100755 blob, otherwise the reason it does not.
fn resolve<'a>(
    link: &'a ListedEntry,
    index: &BTreeMap<&[u8], &'a ListedEntry>,
    targets: &'a BTreeMap<ObjectId, Vec<u8>>,
) -> Result<(), String> {
    let mut resolved: Vec<&[u8]> = link.path.split(|byte| *byte == b'/').collect();
    resolved.pop();
    let mut pending: VecDeque<Pending<'a>> = VecDeque::new();
    let mut followed = 0;
    splice(link, targets, &mut pending, &mut followed)?;
    while let Some((name, text)) = pending.pop_front() {
        match name {
            b"" | b"." => {}
            b".." => {
                if resolved.pop().is_none() {
                    return Err(format!("its target {} leaves the tree", quoted(text)));
                }
            }
            _ => {
                resolved.push(name);
                let path = resolved.join(&b'/');
                let Some(entry) = index.get(path.as_slice()) else {
                    return Err(format!("its target {} is not tracked", quoted(&path)));
                };
                let last = pending.is_empty();
                match entry.mode {
                    MODE_TREE if last => {
                        return Err(format!("its target {} is a directory", quoted(&path)));
                    }
                    MODE_TREE => {}
                    MODE_SYMLINK => {
                        resolved.pop();
                        splice(entry, targets, &mut pending, &mut followed)?;
                    }
                    MODE_EXECUTABLE if last => return Ok(()),
                    mode if last => {
                        return Err(format!(
                            "its target {} is committed {mode:06o}",
                            quoted(&path)
                        ));
                    }
                    _ => {
                        return Err(format!(
                            "its target passes through {}, which is not a directory",
                            quoted(&path)
                        ));
                    }
                }
            }
        }
    }
    let path = resolved.join(&b'/');
    let shown = if path.is_empty() { b".".to_vec() } else { path };
    Err(format!("its target {} is a directory", quoted(&shown)))
}

/// Follows the symlink `link`: counts it against `SYMLINK_HOPS` and puts the
/// components of its target in front of `pending`, to be walked from the
/// link's parent. An absolute target, an exhausted budget or a link text not
/// in `targets` is the reason it does not resolve.
fn splice<'a>(
    link: &ListedEntry,
    targets: &'a BTreeMap<ObjectId, Vec<u8>>,
    pending: &mut VecDeque<Pending<'a>>,
    followed: &mut usize,
) -> Result<(), String> {
    *followed += 1;
    if *followed > SYMLINK_HOPS {
        return Err(format!(
            "it is one of more than {SYMLINK_HOPS} symlinks in a row"
        ));
    }
    let Some(text) = targets.get(&link.id) else {
        return Err(format!(
            "the link text of {} was not read",
            quoted(&link.path)
        ));
    };
    if text.starts_with(b"/") {
        return Err(format!("its target {} is absolute", quoted(text)));
    }
    for name in text.split(|byte| *byte == b'/').rev() {
        pending.push_front((name, text.as_slice()));
    }
    Ok(())
}

/// `bytes` in git's C-style quoting, for prose.
fn quoted(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(bytes)).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// git's tree entry mode of a regular file.
    const PLAIN: u32 = 0o100644;
    /// git's tree entry mode of a gitlink.
    const GITLINK: u32 = 0o160000;
    /// The hooks directory every judging test checks.
    const HOOKS: &[u8] = b"scripts/hooks";

    /// One entry of a hand-built tree: its mode, its path and, for a
    /// symlink, the link text its blob holds.
    type Item<'a> = (u32, &'a [u8], Option<&'a [u8]>);

    /// A file of `mode` at `path`.
    fn file(mode: u32, path: &[u8]) -> Item<'_> {
        (mode, path, None)
    }

    /// A symlink at `path` whose link text is `target`.
    fn link<'a>(path: &'a [u8], target: &'a [u8]) -> Item<'a> {
        (MODE_SYMLINK, path, Some(target))
    }

    /// A directory at `path`.
    fn dir(path: &[u8]) -> Item<'_> {
        (MODE_TREE, path, None)
    }

    /// The listing of a tree holding `items` and every directory above
    /// them, in path order, with an id of its own for each entry, and the
    /// link text of each symlink by its id.
    fn tree(items: &[Item<'_>]) -> (Vec<ListedEntry>, BTreeMap<ObjectId, Vec<u8>>) {
        let mut by_path: BTreeMap<Vec<u8>, (u32, Option<Vec<u8>>)> = BTreeMap::new();
        for (mode, path, text) in items {
            for (index, byte) in path.iter().enumerate() {
                if *byte == b'/' {
                    by_path
                        .entry(path[..index].to_vec())
                        .or_insert((MODE_TREE, None));
                }
            }
            by_path.insert(path.to_vec(), (*mode, text.map(<[u8]>::to_vec)));
        }
        let mut listing = Vec::new();
        let mut targets = BTreeMap::new();
        for (index, (path, (mode, text))) in by_path.into_iter().enumerate() {
            let id = ObjectId::for_test(&format!("{:040x}", index + 1));
            if let Some(text) = text {
                targets.insert(id.clone(), text);
            }
            listing.push(ListedEntry { mode, id, path });
        }
        (listing, targets)
    }

    /// The kind, path and detail of each problem `evaluate_hooks` finds
    /// under `scripts/hooks` in a tree holding `items`.
    fn judge(items: &[Item<'_>]) -> Vec<(&'static str, String, String)> {
        let (listing, targets) = tree(items);
        found(&evaluate_hooks(HOOKS, &listing, &targets))
    }

    /// The time a judging thread has to answer: far above what judging a
    /// hand-built tree takes, so only a walk that never ends reaches it.
    const DEADLINE: std::time::Duration = std::time::Duration::from_secs(10);

    /// `judge(items)`, computed on its own thread that must answer within
    /// `DEADLINE`, so a walk that never ends fails as an assertion instead
    /// of hanging the suite.
    fn judge_within_deadline(items: &[Item<'_>]) -> Vec<(&'static str, String, String)> {
        let (listing, targets) = tree(items);
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            sender
                .send(found(&evaluate_hooks(HOOKS, &listing, &targets)))
                .expect("the test waits for the answer");
        });
        receiver
            .recv_timeout(DEADLINE)
            .unwrap_or_else(|err| panic!("judging did not answer within {DEADLINE:?}: {err}"))
    }

    /// The kind, path and detail of each of `problems`.
    fn found(problems: &[Problem]) -> Vec<(&'static str, String, String)> {
        problems
            .iter()
            .map(|problem| {
                (
                    problem.kind.name(),
                    String::from_utf8_lossy(&problem.path).into_owned(),
                    problem.detail.clone().unwrap_or_default(),
                )
            })
            .collect()
    }

    /// The one problem a hook at `path` with `detail` is.
    fn hook_problem(path: &str, detail: &str) -> Vec<(&'static str, String, String)> {
        vec![("hook_not_executable", path.to_owned(), detail.to_owned())]
    }

    /// The detail of a symlink hook that does not resolve, for `reason`.
    fn unresolved(reason: &str) -> String {
        format!("a symlink that does not resolve to a tracked executable: {reason}")
    }

    /// The status `normalise` refuses `value` with, for `reason`.
    fn not_checked(value: &[u8], reason: &str) -> HookStatus {
        HookStatus::NotChecked {
            value: value.to_vec(),
            reason: reason.to_owned(),
        }
    }

    #[test]
    fn relative_hooks_path_is_normalised() {
        assert_eq!(normalise(b"scripts/hooks"), Ok(HOOKS.to_vec()));
        assert_eq!(normalise(b"./scripts/hooks/"), Ok(HOOKS.to_vec()));
    }

    #[test]
    fn absolute_hooks_path_is_not_checked() {
        assert_eq!(
            normalise(b"/home/ada/hooks"),
            Err(not_checked(b"/home/ada/hooks", ABSOLUTE_REASON))
        );
        assert_eq!(
            ABSOLUTE_REASON,
            "it is an absolute path, outside the commits wsx reads"
        );
    }

    #[test]
    fn hooks_path_with_a_dot_component_is_not_checked() {
        assert_eq!(
            normalise(b"../hooks"),
            Err(not_checked(b"../hooks", OUTSIDE_REASON))
        );
        assert_eq!(
            normalise(b"a/./b"),
            Err(not_checked(b"a/./b", OUTSIDE_REASON))
        );
        assert_eq!(
            OUTSIDE_REASON,
            "it is not a relative path inside the repository"
        );
    }

    #[test]
    fn empty_hooks_path_is_not_checked() {
        assert_eq!(normalise(b""), Err(not_checked(b"", OUTSIDE_REASON)));
        assert_eq!(normalise(b"./"), Err(not_checked(b"./", OUTSIDE_REASON)));
    }

    /// The directory must be a tree at the tip: absent, or a blob, it is not
    /// checked and the reason names it; a tree is checked.
    #[test]
    fn hooks_dir_must_be_a_tree_at_the_tip() {
        let reason = "scripts/hooks is not a directory at the tip of workspace/dev";
        let (absent, _) = tree(&[file(MODE_EXECUTABLE, b"scripts/run")]);
        assert_eq!(
            at_tip(
                b"./scripts/hooks",
                HOOKS.to_vec(),
                &absent,
                b"workspace/dev"
            ),
            not_checked(b"./scripts/hooks", reason)
        );
        let (blob, _) = tree(&[file(MODE_EXECUTABLE, HOOKS)]);
        assert_eq!(
            at_tip(b"scripts/hooks", HOOKS.to_vec(), &blob, b"workspace/dev"),
            not_checked(b"scripts/hooks", reason)
        );
        let (present, _) = tree(&[file(MODE_EXECUTABLE, b"scripts/hooks/pre-push")]);
        assert_eq!(
            at_tip(b"scripts/hooks", HOOKS.to_vec(), &present, b"workspace/dev"),
            HookStatus::Checked {
                dir: HOOKS.to_vec()
            }
        );
    }

    #[test]
    fn executable_hook_passes() {
        assert_eq!(
            judge(&[file(MODE_EXECUTABLE, b"scripts/hooks/pre-push")]),
            []
        );
    }

    #[test]
    fn plain_hook_fails_naming_its_mode() {
        assert_eq!(
            judge(&[file(PLAIN, b"scripts/hooks/pre-push")]),
            hook_problem(
                "scripts/hooks/pre-push",
                "committed 100644; commit it with mode 100755"
            )
        );
    }

    /// A gitlink is a submodule, never a hook git runs, whatever its name.
    #[test]
    fn gitlink_in_the_hooks_dir_is_not_judged() {
        assert_eq!(
            judge(&[
                file(GITLINK, b"scripts/hooks/sub"),
                file(GITLINK, b"scripts/hooks/pre-commit"),
            ]),
            []
        );
    }

    /// A helper the hooks source, in a subdirectory, is not judged.
    #[test]
    fn helper_in_a_subdirectory_is_not_judged() {
        assert_eq!(judge(&[file(PLAIN, b"scripts/hooks/lib/common.sh")]), []);
    }

    /// git never runs a `*.sample` hook, so its mode is not judged.
    #[test]
    fn sample_hook_is_not_judged() {
        assert_eq!(
            judge(&[file(PLAIN, b"scripts/hooks/pre-commit.sample")]),
            []
        );
    }

    /// git runs only files directly in the hooks directory: a file named
    /// after a hook one level down is not judged.
    #[test]
    fn hook_name_in_a_subdirectory_is_not_judged() {
        assert_eq!(judge(&[file(PLAIN, b"scripts/hooks/sub/pre-push")]), []);
    }

    #[test]
    fn symlink_to_an_executable_passes() {
        assert_eq!(
            judge(&[
                link(b"scripts/hooks/pre-commit", b"../bin/a"),
                file(MODE_EXECUTABLE, b"scripts/bin/a"),
            ]),
            []
        );
    }

    /// A `.` component in the link text is skipped, as the filesystem
    /// does: `./../bin/a` from `scripts/hooks` reaches `scripts/bin/a`.
    #[test]
    fn symlink_with_a_dot_component_passes() {
        assert_eq!(
            judge(&[
                link(b"scripts/hooks/pre-commit", b"./../bin/a"),
                file(MODE_EXECUTABLE, b"scripts/bin/a"),
            ]),
            []
        );
    }

    #[test]
    fn symlink_chain_to_an_executable_passes() {
        assert_eq!(
            judge(&[
                link(b"scripts/hooks/pre-commit", b"../l1"),
                link(b"scripts/l1", b"l2"),
                link(b"scripts/l2", b"bin/a"),
                file(MODE_EXECUTABLE, b"scripts/bin/a"),
            ]),
            []
        );
    }

    #[test]
    fn symlink_to_a_plain_file_fails() {
        assert_eq!(
            judge(&[
                link(b"scripts/hooks/pre-commit", b"../bin/a"),
                file(PLAIN, b"scripts/bin/a"),
            ]),
            hook_problem(
                "scripts/hooks/pre-commit",
                &unresolved("its target scripts/bin/a is committed 100644")
            )
        );
    }

    #[test]
    fn dangling_symlink_fails() {
        assert_eq!(
            judge(&[
                link(b"scripts/hooks/pre-commit", b"../bin/a"),
                file(MODE_EXECUTABLE, b"scripts/bin/b"),
            ]),
            hook_problem(
                "scripts/hooks/pre-commit",
                &unresolved("its target scripts/bin/a is not tracked")
            )
        );
    }

    /// From `scripts/hooks`, `../../` is the root, so `../../x` names the
    /// root's `x` and passes when it is executable (control); one more
    /// `../` leaves the tree and fails.
    #[test]
    fn symlink_leaving_the_tree_fails() {
        assert_eq!(
            judge(&[
                link(b"scripts/hooks/pre-commit", b"../../x"),
                file(MODE_EXECUTABLE, b"x"),
            ]),
            []
        );
        assert_eq!(
            judge(&[
                link(b"scripts/hooks/pre-commit", b"../../../x"),
                file(MODE_EXECUTABLE, b"x"),
            ]),
            hook_problem(
                "scripts/hooks/pre-commit",
                &unresolved("its target ../../../x leaves the tree")
            )
        );
    }

    #[test]
    fn absolute_symlink_fails() {
        assert_eq!(
            judge(&[link(b"scripts/hooks/pre-commit", b"/usr/bin/true")]),
            hook_problem(
                "scripts/hooks/pre-commit",
                &unresolved("its target /usr/bin/true is absolute")
            )
        );
    }

    #[test]
    fn symlink_to_a_directory_fails() {
        assert_eq!(
            judge(&[
                link(b"scripts/hooks/pre-commit", b"../bin"),
                file(MODE_EXECUTABLE, b"scripts/bin/a"),
            ]),
            hook_problem(
                "scripts/hooks/pre-commit",
                &unresolved("its target scripts/bin is a directory")
            )
        );
    }

    #[test]
    fn symlink_through_a_symlinked_directory_passes() {
        assert_eq!(
            judge(&[
                link(b"scripts/hooks/pre-commit", b"../lib/a"),
                link(b"scripts/lib", b"tools"),
                file(MODE_EXECUTABLE, b"scripts/tools/a"),
            ]),
            []
        );
    }

    /// `../lib/../run` with `scripts/lib` a link to `vendor/tools`: the
    /// `..` leaves the link's target, so the hook is `scripts/vendor/run`,
    /// not `scripts/run`, where a lexical reading lands. With the modes
    /// swapped (control) the same hook fails naming `scripts/vendor/run`.
    #[test]
    fn dot_dot_after_a_symlinked_directory_leaves_its_target() {
        let items = |vendor_mode, lexical_mode| {
            vec![
                link(b"scripts/hooks/pre-commit", b"../lib/../run"),
                link(b"scripts/lib", b"vendor/tools"),
                dir(b"scripts/vendor/tools"),
                file(vendor_mode, b"scripts/vendor/run"),
                file(lexical_mode, b"scripts/run"),
            ]
        };
        assert_eq!(judge(&items(MODE_EXECUTABLE, PLAIN)), []);
        assert_eq!(
            judge(&items(PLAIN, MODE_EXECUTABLE)),
            hook_problem(
                "scripts/hooks/pre-commit",
                &unresolved("its target scripts/vendor/run is committed 100644")
            )
        );
    }

    #[test]
    fn symlink_through_a_file_fails() {
        assert_eq!(
            judge(&[
                link(b"scripts/hooks/pre-commit", b"../run/x"),
                file(MODE_EXECUTABLE, b"scripts/run"),
            ]),
            hook_problem(
                "scripts/hooks/pre-commit",
                &unresolved("its target passes through scripts/run, which is not a directory")
            )
        );
    }

    /// The links of a chain of `count` symlinks from `scripts/hooks/pre-commit`
    /// (the first) through `scripts/chain/l1`.. to `scripts/bin/x`, an
    /// executable, as (path, link text) pairs.
    fn chain(count: usize) -> Vec<(Vec<u8>, Vec<u8>)> {
        let path = |index: usize| {
            if index == 1 {
                b"scripts/hooks/pre-commit".to_vec()
            } else {
                format!("scripts/chain/l{}", index - 1).into_bytes()
            }
        };
        let target = |index: usize| {
            if index == count {
                b"../bin/x".to_vec()
            } else if index == 1 {
                b"../chain/l1".to_vec()
            } else {
                format!("l{index}").into_bytes()
            }
        };
        (1..=count)
            .map(|index| (path(index), target(index)))
            .collect()
    }

    /// The problems of the tree holding `links` and `scripts/bin/x`.
    fn judge_chain(links: &[(Vec<u8>, Vec<u8>)]) -> Vec<(&'static str, String, String)> {
        let mut items: Vec<Item<'_>> = links
            .iter()
            .map(|(path, target)| link(path, target))
            .collect();
        items.push(file(MODE_EXECUTABLE, b"scripts/bin/x"));
        judge(&items)
    }

    /// A loop fails with the hop-limit reason on each hook in it, within
    /// `DEADLINE`; a chain of exactly `SYMLINK_HOPS` links passes (control)
    /// and one link more fails.
    #[test]
    fn symlink_loop_stops_at_the_hop_limit() {
        let hops = unresolved("it is one of more than 40 symlinks in a row");
        let mut looped = hook_problem("scripts/hooks/pre-commit", &hops);
        looped.extend(hook_problem("scripts/hooks/pre-push", &hops));
        assert_eq!(
            judge_within_deadline(&[
                link(b"scripts/hooks/pre-commit", b"pre-push"),
                link(b"scripts/hooks/pre-push", b"pre-commit"),
            ]),
            looped
        );
        assert_eq!(SYMLINK_HOPS, 40);
        assert_eq!(judge_chain(&chain(SYMLINK_HOPS)), []);
        assert_eq!(
            judge_chain(&chain(SYMLINK_HOPS + 1)),
            hook_problem("scripts/hooks/pre-commit", &hops)
        );
    }

    #[test]
    fn directory_symlink_loop_fails_naming_the_hook() {
        assert_eq!(
            judge_within_deadline(&[
                link(b"scripts/hooks/pre-commit", b"../loop/a"),
                link(b"scripts/loop", b"loop"),
            ]),
            hook_problem(
                "scripts/hooks/pre-commit",
                &unresolved("it is one of more than 40 symlinks in a row")
            )
        );
    }

    /// Only paths in the hooks directory are hooks: a plain `pre-push` in
    /// `scripts/hooksX` is not, one in the hooks directory is (control).
    #[test]
    fn path_beside_the_hooks_dir_is_not_a_hook() {
        assert_eq!(
            judge(&[
                file(MODE_EXECUTABLE, b"scripts/hooks/pre-push"),
                file(PLAIN, b"scripts/hooksX/pre-push"),
            ]),
            []
        );
        assert_eq!(
            judge(&[
                file(MODE_EXECUTABLE, b"scripts/hooks/pre-push"),
                file(PLAIN, b"scripts/hooksX/pre-push"),
                file(PLAIN, b"scripts/hooks/pre-commit"),
            ]),
            hook_problem(
                "scripts/hooks/pre-commit",
                "committed 100644; commit it with mode 100755"
            )
        );
    }

    #[test]
    fn empty_hooks_dir_has_no_problem() {
        assert_eq!(judge(&[dir(b"scripts/hooks/sub/deeper")]), []);
        assert_eq!(
            judge(&[file(MODE_EXECUTABLE, b"scripts/hooks/pre-push")]),
            []
        );
    }

    /// `scripts/lib.sh` committed 100644 is outside the hooks directory and
    /// not judged; the same mode inside it is (control).
    #[test]
    fn scripts_sh_outside_the_hooks_dir_is_not_checked() {
        assert_eq!(
            judge(&[
                file(PLAIN, b"scripts/lib.sh"),
                file(MODE_EXECUTABLE, b"scripts/hooks/pre-push"),
            ]),
            []
        );
        assert_eq!(
            judge(&[
                file(PLAIN, b"scripts/lib.sh"),
                file(PLAIN, b"scripts/hooks/pre-commit")
            ]),
            hook_problem(
                "scripts/hooks/pre-commit",
                "committed 100644; commit it with mode 100755"
            )
        );
    }

    /// Problems come out in path-byte order whatever order the listing
    /// holds them in.
    #[test]
    fn hook_problems_are_sorted_by_path() {
        let (mut listing, targets) = tree(&[
            file(PLAIN, b"scripts/hooks/commit-msg"),
            file(PLAIN, b"scripts/hooks/pre-commit"),
            file(PLAIN, b"scripts/hooks/pre-push"),
        ]);
        listing.reverse();
        let paths: Vec<String> = found(&evaluate_hooks(HOOKS, &listing, &targets))
            .into_iter()
            .map(|(_, path, _)| path)
            .collect();
        assert_eq!(
            paths,
            [
                "scripts/hooks/commit-msg",
                "scripts/hooks/pre-commit",
                "scripts/hooks/pre-push"
            ]
        );
    }
}
