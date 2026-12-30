//! The landed check's re-merge (D-44): which paths a two-parent merge changed
//! itself, against git's automatic merge of its parents.
//!
//! `git diff-tree --remerge-diff` makes that merge, and in the repository it
//! would run the merge drivers and filters the user configured and write its
//! objects there. So its one child runs in a repository of its own: an empty
//! scratch git dir outside this one, with this repository's object directory
//! as an alternate it only reads. The scratch configuration is the only one
//! the child reads, so no driver, filter or promisor remote is defined in it
//! whatever its name and wherever it is configured, and what git writes goes
//! into the scratch directory, which is removed after the child has ended,
//! killed or not.
//!
//! Without the user's drivers git would merge their paths as text, which could
//! find nothing where the driver would have. So the paths are asked for their
//! `merge` attribute first, in the repository, and one that another driver
//! would merge conflicts in the scratch repository.
//!
//! What git's merge answers cannot show every such path: a rename on both
//! sides is merged under a name neither parent has, and a submodule both moved
//! keeps the first parent's commit. So the paths both parents changed are also
//! counted by a rule of wsx's own (`both_changed`, D-48), whatever the re-merge
//! says, which can only refuse more.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::ffi::{OsStr, OsString};
use std::fs::{self, DirBuilder};
use std::io::ErrorKind;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::merge::{FETCH_DEADLINE, shown};
use super::patches::{EVERY_SUBMODULE, no_fsmonitor, succeeded};
use super::quote::{c_quote, c_unquote_start};
use super::repo::Repo;
use super::{Error, Git, NO_REPLACE_OBJECTS, ObjectId};

/// The re-merge, fed the merge's id. `--always` prints the id of a merge that
/// changed nothing as well: without it git says nothing, with exit 0, for a
/// merge it changed nothing in and for one it cannot find.
const REMERGE_ARGS: [&str; 9] = [
    "diff-tree",
    "--stdin",
    "--always",
    "--remerge-diff",
    "-r",
    "--no-renames",
    "--name-only",
    "-z",
    EVERY_SUBMODULE,
];

/// The settings git reads for an automatic merge: how it finds renames, which
/// are only values and go to the scratch repository as they are, and the ones
/// that can put a driver on a path with no `merge` attribute or in place of
/// a built-in one.
const SETTINGS_ARGS: [&str; 4] = [
    "config",
    "-z",
    "--get-regexp",
    r"^(diff\.(renames|renamelimit)|merge\.(renames|renamelimit|directoryrenames|default|(text|union)\.driver))$",
];

/// What makes git fetch the blobs a comparison needs: it counts the changed
/// lines, for which it asks a partial clone's remote for all of them at once.
/// Fed a commit and the one to compare it with per line.
const OBTAIN_ARGS: [&str; 8] = [
    "diff-tree",
    "--stdin",
    "-r",
    "--numstat",
    "--no-renames",
    "--no-ext-diff",
    "--no-textconv",
    EVERY_SUBMODULE,
];

/// The driver of the scratch repository: it reports a conflict and leaves the
/// id of the merge that is judged, with nothing but the shell's own commands.
/// No file in that merge can hold the id, which is a hash over those files,
/// and neither can one in a commit below it. So the result differs from the
/// path's content there whatever that is, also after a merge of several merge
/// bases, where the text is a base that neither side equals (RR-01).
const CONFLICT_DRIVER: &str = "wsx-conflict";

/// The longest line git reads in an attributes file; it skips a longer one.
const ATTRIBUTE_LINE_MAX: usize = 2048;

impl Repo {
    /// The paths two-parent `merge` of `parents` changed itself: those where
    /// it differs from git's automatic merge of the parents, plus those both
    /// parents changed that are submodules or that a merge driver other than
    /// git's text and union merges would have merged (`both_changed`). Nothing
    /// the user configured runs, and nothing is written in the repository (see
    /// the module doc) but what git fetches into a partial clone where it may.
    /// An answer that does not name the merge, or a child that reports an error
    /// with exit 0, is an error, never an empty list. When that fetch failed or
    /// ran out of time and the rest then fails with an error that names an object
    /// that is not here, the fetch's error is the one returned, since it says why.
    pub(super) fn remerge_paths(
        &self,
        git: &Git,
        merge: &ObjectId,
        parents: [&ObjectId; 2],
    ) -> Result<BTreeSet<Vec<u8>>, Error> {
        let obtained = if git.lazy_fetch_is_off() || !self.is_partial_clone() {
            Ok(())
        } else {
            self.obtain_merge_objects(git, merge, parents, FETCH_DEADLINE)
        };
        self.remerge_paths_here(git, merge, parents)
            .map_err(|err| match obtained {
                // When that cannot be told, what stopped the re-merge.
                Err(first)
                    if self
                        .lacks_object_in_partial_clone(git, &err)
                        .unwrap_or(false) =>
                {
                    first
                }
                _ => err,
            })
    }

    /// `remerge_paths` with the objects that are here.
    fn remerge_paths_here(
        &self,
        git: &Git,
        merge: &ObjectId,
        parents: [&ObjectId; 2],
    ) -> Result<BTreeSet<Vec<u8>>, Error> {
        let settings = self.merge_settings(git)?;
        let both = self.both_changed(git, merge, parents)?;
        let drivers = self.merge_drivers(git, merge, parents, &settings, &both.content)?;
        let scratch = ScratchRepo::new(merge, &settings, &drivers)?;
        let objects = self.object_directories(git)?;
        let args: Vec<OsString> = [NO_REPLACE_OBJECTS]
            .into_iter()
            .chain(REMERGE_ARGS)
            .map(OsString::from)
            .collect();
        let null = OsStr::new("/dev/null");
        let one = OsStr::new("1");
        let vars = [
            ("GIT_DIR", scratch.path.as_os_str()),
            ("GIT_ALTERNATE_OBJECT_DIRECTORIES", objects.as_os_str()),
            ("GIT_CONFIG_GLOBAL", null),
            ("GIT_CONFIG_SYSTEM", null),
            ("GIT_CONFIG_NOSYSTEM", one),
            ("GIT_ATTR_NOSYSTEM", one),
        ];
        let stdout = git.run_reporting_errors(
            &scratch.path,
            &args,
            format!("{merge}\n").as_bytes(),
            &["GIT_ATTR_SOURCE", "GIT_EXTERNAL_DIFF"],
            &vars,
        )?;
        let mut paths = named_paths(&stdout, std::slice::from_ref(merge)).map_err(|problem| {
            Error::GitBadOutput {
                argv: args,
                problem,
            }
        })?;
        paths.extend(both.submodules);
        let other = drivers
            .into_iter()
            .filter(|(path, driver)| *driver == Driver::Other && both.content.contains(path));
        paths.extend(other.map(|(path, _)| path));
        Ok(paths)
    }

    /// The paths that count as changed in `merge` whatever it holds and
    /// whatever git's merge of the parents gives, once their driver is known
    /// (D-48). They are read from the trees alone, without rename detection:
    ///
    /// - A path each parent changed against a merge base, unless both hold the
    ///   same there.
    /// - A path both parents removed, when each also added one: git may take
    ///   that for a file both renamed, whose content it merges under this old
    ///   name. Without an added path on each side there is no such rename, and
    ///   a file that is gone on both sides has nothing to merge.
    /// - A path `merge` holds that neither parent has: git puts one there when
    ///   one side renamed the directory and the other the file in it.
    ///
    /// With several merge bases the changes against any of them count, since
    /// the base git merges with is made of all of them. Without one, every
    /// path of a parent is a change.
    fn both_changed(
        &self,
        git: &Git,
        merge: &ObjectId,
        [ours, theirs]: [&ObjectId; 2],
    ) -> Result<BothChanged, Error> {
        let mut submodules = BTreeSet::new();
        let mut sides = [Side::default(), Side::default()];
        let bases = self.merge_bases(git, ours, theirs)?;
        for base in &bases {
            for (side, parent) in sides.iter_mut().zip([ours, theirs]) {
                for change in self.raw_changes(git, base, parent)? {
                    if change.old.is_submodule() {
                        submodules.insert(change.path.clone());
                    }
                    side.adds |= change.old.is_absent();
                    side.now.insert(change.path, change.new);
                }
            }
        }
        if bases.is_empty() {
            for change in self.raw_changes(git, ours, theirs)? {
                if !change.old.is_absent() && !change.new.is_absent() {
                    sides[0].now.insert(change.path.clone(), change.old);
                    sides[1].now.insert(change.path, change.new);
                }
            }
        }
        let [ours_side, theirs_side] = sides;
        let renames = ours_side.adds && theirs_side.adds;
        let mut content = BTreeSet::new();
        let mut moved = BTreeSet::new();
        for (path, one) in ours_side.now {
            let Some(other) = theirs_side.now.get(&path) else {
                continue;
            };
            if one != *other {
                if submodules.contains(&path) || one.is_submodule() || other.is_submodule() {
                    moved.insert(path.clone());
                }
                content.insert(path);
            } else if one.is_absent() && renames {
                content.insert(path);
            }
        }
        let new_in_merge = |parent: &ObjectId| -> Result<BTreeSet<Vec<u8>>, Error> {
            let changes = self.raw_changes(git, parent, merge)?.into_iter();
            let added = changes.filter(|change| change.old.is_absent());
            Ok(added.map(|change| change.path).collect())
        };
        content.extend(&new_in_merge(ours)? & &new_in_merge(theirs)?);
        Ok(BothChanged {
            content,
            submodules: moved,
        })
    }

    /// What differs between the trees of `old` and `new`, path by path, from
    /// one `git diff-tree --raw` child. It reads no blob.
    fn raw_changes(
        &self,
        git: &Git,
        old: &ObjectId,
        new: &ObjectId,
    ) -> Result<Vec<RawChange>, Error> {
        let mut args: Vec<OsString> = ["diff-tree", "-r", "--raw", "--no-abbrev", "--no-renames"]
            .map(OsString::from)
            .to_vec();
        args.extend(["-z".into(), EVERY_SUBMODULE.into()]);
        args.extend([old.to_string().into(), new.to_string().into()]);
        let (argv, output) = self.history_read(git, no_fsmonitor(args))?;
        let stdout = succeeded(argv.clone(), output)?;
        raw_changes(&stdout).ok_or_else(|| Error::GitBadOutput {
            argv,
            problem: format!("{} is not a raw diff", shown(&stdout)),
        })
    }

    /// Has git fetch, in this repository, what re-merging `parents` into
    /// `merge` can read and a partial clone left out, since the scratch
    /// repository has no remote (D-46): the trees and blobs that differ
    /// between the parents, their merge bases and the bases of those, which
    /// is every file either side changed, renamed ones included, and the
    /// trees of the merge. git asks for the blobs of one comparison at once.
    /// Each child may take `deadline`, a fetch's and not a local read's, and
    /// asks for no password on the terminal, as `fetch_branch`'s; past it the
    /// git child alone is stopped, for the reason `FETCH_DEADLINE` gives. An
    /// error does not say that the re-merge must fail, which may not need all
    /// of it.
    fn obtain_merge_objects(
        &self,
        git: &Git,
        merge: &ObjectId,
        [ours, theirs]: [&ObjectId; 2],
        deadline: Duration,
    ) -> Result<(), Error> {
        let mut commits = vec![ours.clone(), theirs.clone()];
        let mut pairs = vec![(ours.clone(), theirs.clone())];
        let mut walked = HashSet::new();
        while let Some((one, other)) = pairs.pop() {
            if !walked.insert((one.to_string(), other.to_string())) {
                continue;
            }
            let bases = self.merge_bases(git, &one, &other)?;
            for (at, base) in bases.iter().enumerate() {
                if !commits.contains(base) {
                    commits.push(base.clone());
                }
                pairs.extend(bases[..at].iter().map(|with| {
                    // One order for a pair, so that it is walked once.
                    let (low, high) = if with.to_string() < base.to_string() {
                        (with, base)
                    } else {
                        (base, with)
                    };
                    (low.clone(), high.clone())
                }));
            }
        }
        // A blob that differs between any two of them differs from the first
        // parent's in one of the two.
        let lines: String = commits[1..]
            .iter()
            .map(|commit| format!("{commit} {ours}\n"))
            .collect();
        let blobs = OBTAIN_ARGS.map(OsString::from);
        self.fetching_history_read(git, &blobs, lines.as_bytes(), deadline)?;
        let trees = [
            "diff-tree",
            "--stdin",
            "-r",
            "--no-renames",
            "--name-only",
            EVERY_SUBMODULE,
        ]
        .map(OsString::from);
        let line = format!("{merge} {ours}\n");
        self.fetching_history_read(git, &trees, line.as_bytes(), deadline)?;
        Ok(())
    }

    /// The `SETTINGS_ARGS` records git resolves here, in order: each key in
    /// git's lower case, and its value, `None` for a key without one.
    fn merge_settings(&self, git: &Git) -> Result<Vec<Setting>, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let output = git.run_without_var(cwd, SETTINGS_ARGS, "GIT_CONFIG")?;
        // git's answer that no key matched. What it may say on stderr beside it,
        // of an alternate that is gone, has nothing to do with the keys.
        if output.status.code() == Some(1) && output.stdout.is_empty() {
            return Ok(Vec::new());
        }
        let argv = || SETTINGS_ARGS.iter().map(OsString::from).collect();
        if !output.status.success() {
            return Err(Error::GitFailed {
                argv: argv(),
                status: output.status.code(),
                stderr: output.stderr,
            });
        }
        nul_records(&output.stdout)
            .and_then(|records| records.into_iter().map(setting).collect())
            .ok_or_else(|| Error::GitBadOutput {
                argv: argv(),
                problem: format!("{} is not config records", shown(&output.stdout)),
            })
    }

    /// The paths that differ between `parents` and those of `more`, together
    /// every one git could have to merge content for, whose merge is not git's
    /// text merge, each with its driver. The `merge` attribute is read as the worktree has it and as
    /// `merge` holds it, each with the repository's and the user's attributes
    /// files; when the two disagree the driver that conflicts more counts.
    fn merge_drivers(
        &self,
        git: &Git,
        merge: &ObjectId,
        [ours, theirs]: [&ObjectId; 2],
        settings: &[Setting],
        more: &BTreeSet<Vec<u8>>,
    ) -> Result<Vec<(Vec<u8>, Driver)>, Error> {
        let mut args: Vec<OsString> = ["diff-tree", "-r", "--no-renames", "--name-only", "-z"]
            .map(OsString::from)
            .to_vec();
        args.push(EVERY_SUBMODULE.into());
        args.extend([ours.to_string().into(), theirs.to_string().into()]);
        let (argv, output) = self.history_read(git, no_fsmonitor(args))?;
        let mut differing = succeeded(argv, output)?;
        let listed: HashSet<Vec<u8>> = differing
            .split(|byte| *byte == 0)
            .map(<[u8]>::to_vec)
            .collect();
        for path in more.iter().filter(|path| !listed.contains(*path)) {
            differing.extend_from_slice(path);
            differing.push(0);
        }
        if differing.is_empty() {
            return Ok(Vec::new());
        }
        let here = self.merge_attributes(git, None, &differing)?;
        let there = self.merge_attributes(git, Some(merge), &differing)?;
        let paths = differing.split(|byte| *byte == 0);
        Ok(paths
            .zip(here.into_iter().zip(there))
            .map(|(path, (here, there))| {
                let driver = |value: Vec<u8>| Driver::of(&value, settings);
                (path.to_vec(), driver(here).max(driver(there)))
            })
            .filter(|(_, driver)| *driver != Driver::Text)
            .collect())
    }

    /// The `merge` attribute `git check-attr` gives each of the
    /// NUL-terminated `paths`, in their order: with the attributes files of
    /// `source`'s tree, or without it of the worktree. It only reads.
    fn merge_attributes(
        &self,
        git: &Git,
        source: Option<&ObjectId>,
        paths: &[u8],
    ) -> Result<Vec<Vec<u8>>, Error> {
        let mut args: Vec<OsString> = vec!["check-attr".into()];
        args.extend(source.map(|id| format!("--source={id}").into()));
        args.extend(["-z", "--stdin", "merge"].map(OsString::from));
        let stdout = self.fed_history_read(git, &args, paths)?;
        attribute_values(&stdout, paths).ok_or_else(|| Error::GitBadOutput {
            argv: args,
            problem: format!("{} is not one answer per path", shown(&stdout)),
        })
    }

    /// The object directories git reads here, as one
    /// `GIT_ALTERNATE_OBJECT_DIRECTORIES` value for a child that runs
    /// elsewhere: the repository's own, or the one the environment names in
    /// its place, then those the environment adds. git follows the alternates
    /// each of them names by itself.
    fn object_directories(&self, git: &Git) -> Result<OsString, Error> {
        let cwd = self.worktree().unwrap_or(self.git_dir());
        let own = match git.inherited_var(cwd, "GIT_OBJECT_DIRECTORY")? {
            Some(set) => cwd.join(set),
            None => self.common_dir().join("objects"),
        };
        let mut value = c_quoted(own.as_os_str().as_bytes());
        if let Some(added) = git.inherited_var(cwd, "GIT_ALTERNATE_OBJECT_DIRECTORIES")? {
            for entry in alternates(added.as_bytes()) {
                let path = cwd.join(OsStr::from_bytes(&entry));
                value.push(b':');
                value.extend_from_slice(&c_quoted(path.as_os_str().as_bytes()));
            }
        }
        Ok(OsString::from_vec(value))
    }
}

/// What `Repo::both_changed` finds.
struct BothChanged {
    /// The paths that count when a driver other than git's text and union
    /// merges is on them.
    content: BTreeSet<Vec<u8>>,
    /// The submodules, which count without one: git merges them by their
    /// history, and says what it cannot merge only in a message.
    submodules: BTreeSet<Vec<u8>>,
}

/// What one parent has at the paths it changed against a merge base.
#[derive(Default)]
struct Side {
    now: BTreeMap<Vec<u8>, Entry>,
    /// Whether it has a path a merge base has not.
    adds: bool,
}

/// A path's entry in a tree: the mode and the object id as git prints them,
/// the mode all zeros where the path is not there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    mode: Vec<u8>,
    id: Vec<u8>,
}

impl Entry {
    fn is_absent(&self) -> bool {
        self.mode == b"000000"
    }

    fn is_submodule(&self) -> bool {
        self.mode == b"160000"
    }
}

/// One record of a raw diff.
#[derive(Debug, PartialEq, Eq)]
struct RawChange {
    path: Vec<u8>,
    old: Entry,
    new: Entry,
}

/// The records of `git diff-tree --raw --no-renames -z`, each `:<mode> <mode>
/// <id> <id> <status>` and the path; `None` for anything else.
fn raw_changes(stdout: &[u8]) -> Option<Vec<RawChange>> {
    let records = nul_records(stdout)?;
    let pairs = records.chunks(2);
    pairs
        .map(|pair| {
            let [header, path] = pair else { return None };
            let fields: Vec<&[u8]> = header.strip_prefix(b":")?.split(|b| *b == b' ').collect();
            let [old_mode, new_mode, old_id, new_id, _] = fields.as_slice() else {
                return None;
            };
            let entry = |mode: &[u8], id: &[u8]| {
                ObjectId::from_hex(id).filter(|_| mode.len() == 6)?;
                Some(Entry {
                    mode: mode.to_vec(),
                    id: id.to_vec(),
                })
            };
            Some(RawChange {
                path: path.to_vec(),
                old: entry(old_mode, old_id)?,
                new: entry(new_mode, new_id)?,
            })
        })
        .collect()
}

/// One configuration record: the key in git's lower case, and its value.
type Setting = (Vec<u8>, Option<Vec<u8>>);

/// How git merges the content of a path both parents changed, by how much of
/// it conflicts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Driver {
    /// Both sides' lines, never a conflict.
    Union,
    /// git's text merge.
    Text,
    /// Anything else: a configured driver, one that is named and not
    /// configured, or git's binary merge.
    Other,
}

impl Driver {
    /// The driver `git check-attr`'s `value` of the `merge` attribute
    /// selects under `settings`.
    fn of(value: &[u8], settings: &[Setting]) -> Driver {
        let last = |key: &[u8]| settings.iter().rev().find(|(name, _)| name == key);
        let named = |name: &[u8]| {
            let replaced = last(&[b"merge.", name, b".driver"].concat()).is_some();
            match name {
                b"text" if !replaced => Driver::Text,
                b"union" if !replaced => Driver::Union,
                _ => Driver::Other,
            }
        };
        match value {
            b"set" => Driver::Text,
            b"unset" => Driver::Other,
            b"unspecified" => match last(b"merge.default") {
                None => Driver::Text,
                Some((_, default)) => named(default.as_deref().unwrap_or_default()),
            },
            name => named(name),
        }
    }
}

/// The NUL-terminated records of `output`; `None` when the last one is not
/// terminated.
fn nul_records(output: &[u8]) -> Option<Vec<&[u8]>> {
    if output.is_empty() {
        return Some(Vec::new());
    }
    Some(
        output
            .strip_suffix(b"\0")?
            .split(|byte| *byte == 0)
            .collect(),
    )
}

/// A `git config -z --get-regexp` record: the key, then a newline and the
/// value when it has one.
fn setting(record: &[u8]) -> Option<Setting> {
    let mut parts = record.splitn(2, |byte| *byte == b'\n');
    let key = parts.next().filter(|key| key.contains(&b'.'))?;
    Some((key.to_vec(), parts.next().map(<[u8]>::to_vec)))
}

/// The values in `stdout`, `git check-attr -z`'s path, attribute and value
/// for each of the NUL-terminated `paths`; `None` unless it answers exactly
/// those, in order.
fn attribute_values(stdout: &[u8], paths: &[u8]) -> Option<Vec<Vec<u8>>> {
    let paths = nul_records(paths)?;
    let fields = nul_records(stdout)?;
    let answers = fields.chunks(3);
    if answers.len() != paths.len() {
        return None;
    }
    answers
        .zip(paths)
        .map(|(answer, path)| match answer {
            [named, attribute, value] if *named == path && *attribute == b"merge" => {
                Some(value.to_vec())
            }
            _ => None,
        })
        .collect()
}

/// The paths in `stdout`, what `git diff-tree --stdin --always --name-only
/// -z` prints for `ids`: each id as git comes to it, then that commit's
/// paths. An id that is not there, or not in its turn, is an error naming it:
/// git skips a commit it cannot read without a word and with exit 0, so a list
/// without its id says nothing about it.
pub(super) fn named_paths(stdout: &[u8], ids: &[ObjectId]) -> Result<BTreeSet<Vec<u8>>, String> {
    let records = nul_records(stdout).ok_or_else(|| format!("{} is cut short", shown(stdout)))?;
    let mut waiting = ids.iter().map(ToString::to_string).peekable();
    let mut begun = false;
    let mut paths = BTreeSet::new();
    for record in records {
        if waiting.next_if(|id| id.as_bytes() == record).is_some() {
            begun = true;
        } else if begun {
            paths.insert(record.to_vec());
        } else {
            return Err(format!("{} belongs to no commit", shown(record)));
        }
    }
    match waiting.next() {
        None => Ok(paths),
        Some(id) => Err(format!("nothing for {id}, so what it changed is not known")),
    }
}

/// The paths in `list`, a `GIT_ALTERNATE_OBJECT_DIRECTORIES` value, each read
/// by itself as git reads it: up to the next colon, or what a quoted string
/// holds when the entry is one, and nothing for an entry that starts with
/// `#` or is empty.
fn alternates(mut list: &[u8]) -> Vec<Vec<u8>> {
    let mut paths = Vec::new();
    while !list.is_empty() {
        let plain = list.iter().position(|byte| *byte == b':');
        let plain = plain.unwrap_or(list.len());
        let (path, end) = match list[0] {
            b'#' => (Vec::new(), plain),
            b'"' => c_unquote_start(list).unwrap_or_else(|_| (list[..plain].to_vec(), plain)),
            _ => (list[..plain].to_vec(), plain),
        };
        if !path.is_empty() {
            paths.push(path);
        }
        list = list.get(end + 1..).unwrap_or_default();
    }
    paths
}

/// `raw` in double quotes with git's escapes, whether it needs them or not.
fn c_quoted(raw: &[u8]) -> Vec<u8> {
    let quoted = c_quote(raw);
    if quoted.starts_with(b"\"") {
        quoted
    } else {
        [b"\"", quoted.as_slice(), b"\""].concat()
    }
}

/// The attributes file that puts each of `drivers` on its path and on no
/// other. A path whose line git would skip for its length has every path
/// conflict instead, and one that is merged with git's union merge is left out
/// then, which makes it conflict where the lines do.
fn attributes(drivers: &[(Vec<u8>, Driver)]) -> Vec<u8> {
    let mut lines = Vec::new();
    let mut everywhere = false;
    for (path, driver) in drivers {
        let mut pattern = vec![b'/'];
        for byte in path {
            if matches!(byte, b'*' | b'?' | b'[' | b'\\') {
                pattern.push(b'\\');
            }
            pattern.push(*byte);
        }
        let name = match driver {
            Driver::Union => "union",
            Driver::Text => "text",
            Driver::Other => CONFLICT_DRIVER,
        };
        let mut line = c_quoted(&pattern);
        line.extend_from_slice(format!(" merge={name}\n").as_bytes());
        if line.len() < ATTRIBUTE_LINE_MAX {
            lines.extend(line);
        } else if *driver == Driver::Other {
            everywhere = true;
        }
    }
    if everywhere {
        lines = format!("* merge={CONFLICT_DRIVER}\n").into_bytes();
    }
    lines
}

/// The scratch repository's configuration: the object format of `id`, the
/// conflict driver, no attributes file but its own, and the rename settings
/// among `settings`. git's commit graph and multi-pack index stay unread:
/// it reports a damaged one as an error and goes on without it, which would
/// read here as a failure.
fn configuration(id: &ObjectId, settings: &[Setting]) -> Vec<u8> {
    let format = if id.to_string().len() == 64 {
        "sha256"
    } else {
        "sha1"
    };
    let mut text = format!(
        "[core]\n\trepositoryformatversion = 1\n\tbare = true\n\tattributesFile = /dev/null\n\
         \tcommitGraph = false\n\tmultiPackIndex = false\n\
         [extensions]\n\tobjectFormat = {format}\n\
         [merge \"{CONFLICT_DRIVER}\"]\n\tdriver = \"echo {id} >%A; exit 1\"\n"
    )
    .into_bytes();
    for (key, value) in settings {
        let mut parts = key.splitn(2, |byte| *byte == b'.');
        let (Some(section), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        if name == b"default" || name.ends_with(b".driver") {
            continue;
        }
        text.extend_from_slice(&[b"[", section, b"]\n\t", name].concat());
        if let Some(value) = value {
            text.extend_from_slice(b" = \"");
            for byte in value {
                match byte {
                    b'\n' => text.extend_from_slice(b"\\n"),
                    b'"' | b'\\' => text.extend_from_slice(&[b'\\', *byte]),
                    byte => text.push(*byte),
                }
            }
            text.push(b'"');
        }
        text.push(b'\n');
    }
    text
}

/// The directory `named`, the system's temporary one, from the root: the child
/// starts in the scratch repository and would read a relative one from there
/// (RR-04). An empty `TMPDIR` names none, so it is `/tmp`.
fn temp_root(named: &Path) -> std::io::Result<PathBuf> {
    if named.as_os_str().is_empty() {
        return Ok(PathBuf::from("/tmp"));
    }
    std::path::absolute(named)
}

/// An empty git dir of wsx's own, readable by this user alone, removed when
/// dropped.
pub(super) struct ScratchRepo {
    pub(super) path: PathBuf,
}

impl ScratchRepo {
    /// A scratch repository for re-merging `merge`, in the system's temporary
    /// directory. Its directory is made by this call or not at all, so nothing
    /// another user put there is used.
    fn new(
        merge: &ObjectId,
        settings: &[Setting],
        drivers: &[(Vec<u8>, Driver)],
    ) -> Result<ScratchRepo, Error> {
        let scratch = Self::with_config(&configuration(merge, settings))?;
        fs::write(scratch.path.join("info/attributes"), attributes(drivers))
            .map_err(|source| scratch_error(&scratch.path, source))?;
        Ok(scratch)
    }

    pub(super) fn with_config(config: &[u8]) -> Result<ScratchRepo, Error> {
        static MADE: AtomicU32 = AtomicU32::new(0);
        let named = std::env::temp_dir();
        let parent = temp_root(&named).map_err(|source| scratch_error(&named, source))?;
        let path = loop {
            let count = MADE.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!("wsx-remerge-{}-{count}", std::process::id()));
            match DirBuilder::new().mode(0o700).create(&path) {
                Ok(()) => break path,
                // Left by a killed run whose process id came round again.
                Err(err) if err.kind() == ErrorKind::AlreadyExists => {}
                Err(source) => return Err(scratch_error(&path, source)),
            }
        };
        let scratch = ScratchRepo { path };
        let fill = || {
            for dir in ["objects", "refs", "info"] {
                fs::create_dir(scratch.path.join(dir))?;
            }
            fs::write(scratch.path.join("HEAD"), "ref: refs/heads/none\n")?;
            fs::write(scratch.path.join("config"), config)
        };
        fill().map_err(|source| scratch_error(&scratch.path, source))?;
        Ok(scratch)
    }
}

fn scratch_error(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        what: format!(
            "make a scratch repository at {}",
            String::from_utf8_lossy(&c_quote(path.as_os_str().as_bytes()))
        ),
        source,
    }
}

impl Drop for ScratchRepo {
    fn drop(&mut self) {
        // Best effort: it holds nothing a later run reads, and the answer is
        // already in hand or already an error.
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use proptest::prelude::*;
    use proptest::test_runner::Config;

    use super::super::testing::{self, Env, Scratch, T0, TICK};
    use super::super::{Error, Git, ObjectId, Repo};
    use super::{alternates, attribute_values, named_paths};

    /// Proptest's own default is 256.
    const PROPERTY_CASES: u32 = 256;

    /// A repository with one merge of two branches that each changed `FILES`,
    /// at lines apart, so git's text merge of them is clean.
    struct Merged {
        scratch: Scratch,
        dir: PathBuf,
        epoch: i64,
    }

    /// Names both branches change: plain ones, and ones an attributes file
    /// reads as a pattern, a comment or a quoted string.
    const FILES: [&str; 10] = [
        "f",
        "axb",
        "a*b",
        "sub/[f]",
        "sub/f",
        "sp ace",
        "!not",
        "#hash",
        "back\\slash",
        "qu\"ote\nl\u{e9}",
    ];

    fn ok<T>(result: Result<T, String>) -> T {
        result.unwrap_or_else(|err| panic!("{err}"))
    }

    impl Merged {
        /// The repository with its clean merge at HEAD.
        fn new(name: &str, init: &[&str]) -> Merged {
            Merged::with_attributes(name, init, None)
        }

        /// `new`, with `attributes` as the `.gitattributes` of every commit.
        fn with_attributes(name: &str, init: &[&str], attributes: Option<&str>) -> Merged {
            let scratch = ok(Scratch::new(name));
            let dir = scratch.root.join("repo");
            let mut merged = Merged {
                scratch,
                dir,
                epoch: T0,
            };
            let root = merged.scratch.root.clone();
            merged.git(
                &root,
                &[&["init", "-q", "-b", "main"], init, &["repo"]].concat(),
            );
            let dir = merged.dir.clone();
            if let Some(attributes) = attributes {
                ok(testing::write(
                    &dir.join(".gitattributes"),
                    attributes.as_bytes(),
                ));
            }
            merged.commit("base", None);
            merged.git(&dir, &["checkout", "-q", "-b", "side"]);
            merged.commit("side", Some(9));
            merged.git(&dir, &["checkout", "-q", "main"]);
            merged.commit("main", Some(1));
            merged.git(&dir, &["merge", "-q", "--no-edit", "side"]);
            merged
        }

        fn git(&self, dir: &Path, args: &[&str]) -> String {
            let stdout = ok(testing::git_ok(&self.scratch, dir, args));
            String::from_utf8_lossy(&stdout).trim_end().to_owned()
        }

        /// `FILES` with ten lines each, `line` of them changed, committed.
        fn commit(&mut self, message: &str, line: Option<usize>) {
            for file in FILES {
                let text: String = (0..10)
                    .map(|at| match line {
                        Some(line) if line == at => format!("{message}\n"),
                        _ => format!("{at}\n"),
                    })
                    .collect();
                ok(testing::write(&self.dir.join(file), text.as_bytes()));
            }
            self.epoch += TICK;
            ok(testing::commit_all(
                &self.scratch,
                &self.dir,
                message,
                self.epoch,
            ));
        }

        fn head(&self) -> ObjectId {
            ok(testing::object_id(&self.scratch, &self.dir, "HEAD"))
        }

        /// `merge_own_paths` of `merge`, asked in `dir` with `env`.
        fn own_paths_in(
            &self,
            dir: &Path,
            env: Env,
            merge: &ObjectId,
        ) -> Result<Vec<String>, Error> {
            let repo = Repo::discover(dir).unwrap_or_else(|err| panic!("discover: {err}"));
            let paths = repo.merge_own_paths(&Git::for_repo(env, &repo), merge)?;
            let text = |path: Vec<u8>| String::from_utf8(path).expect("a UTF-8 path");
            Ok(paths.into_iter().map(text).collect())
        }

        fn own_paths(&self) -> Vec<String> {
            self.own_paths_in(&self.dir, self.scratch.env.clone(), &self.head())
                .unwrap_or_else(|err| panic!("merge_own_paths: {err}"))
        }

        /// The merge with `line` of `f` edited in it as well.
        fn edit_the_merge(&self) {
            ok(testing::write(&self.dir.join("f"), b"edited\n"));
            self.git(&self.dir, &["commit", "-q", "-a", "--amend", "--no-edit"]);
        }

        /// What git's own re-merge in the repository prints, which runs what
        /// the user configured; `global` options go before its name.
        fn plain_remerge(&self, global: &[&str]) -> String {
            let args = ["diff-tree", "--remerge-diff", "-r", "--name-only", "HEAD"];
            self.git(&self.dir, &[global, &args].concat())
        }
    }

    /// How both parents of a merge changed one file, or one submodule.
    #[derive(Clone, Copy, Debug)]
    enum Shape {
        /// Both edited it.
        Edited,
        /// Both renamed it, to two names, and edited it.
        RenamedApart,
        /// One renamed it, the other edited it.
        RenamedOnce,
        /// One renamed its directory, the other the file.
        Directory,
        /// Both moved the submodule.
        Submodule,
    }

    const SHAPES: [Shape; 5] = [
        Shape::Edited,
        Shape::RenamedApart,
        Shape::RenamedOnce,
        Shape::Directory,
        Shape::Submodule,
    ];

    impl Shape {
        /// The path that counts: the one git merges the content for.
        fn path(self) -> &'static str {
            match self {
                Shape::Edited | Shape::RenamedApart => "f",
                Shape::RenamedOnce => "new",
                Shape::Directory => "lib/g",
                Shape::Submodule => "sm",
            }
        }
    }

    /// What a merge holds where its parents' changes meet.
    #[derive(Clone, Debug)]
    enum Held {
        /// Both sides' edits, which is git's text merge.
        Both,
        /// The first or the second parent's.
        Parent(usize),
        Base,
        /// The id of the first or the second parent.
        ParentId(usize),
        Text(String),
        /// Nothing is there.
        Nothing,
    }

    /// `merge_own_paths` of a merge whose parents changed a file as `shape`
    /// says and that holds `held`, with `driver` on the path that counts.
    fn paths_of(shape: Shape, held: &Held, driver: &str) -> Vec<String> {
        let merged = Merged::new("remerge-shape", &[]);
        let dir = &merged.dir;
        let git = |args: &[&str]| merged.git(dir, args);
        let write = |path: &str, text: &str| ok(testing::write(&dir.join(path), text.as_bytes()));
        let text = |first: &str, last: &str| {
            let middle: String = (1..9).map(|line| format!("{line}\n")).collect();
            format!("{first}\n{middle}{last}\n")
        };
        let sides = [text("one", "9"), text("0", "two")];
        let submodules = ["a", "b", "c", "d"].map(|digit| digit.repeat(40));
        let link = |id: &str| {
            let entry = format!("160000,{id},sm");
            git(&["update-index", "--add", "--cacheinfo", &entry]);
        };
        git(&["checkout", "-q", "-b", "fork", "main~2"]);
        link(&submodules[0]);
        git(&["commit", "-q", "-m", "fork"]);
        for (side, name) in ["one", "two"].into_iter().enumerate() {
            git(&["checkout", "-q", "-b", name, "fork"]);
            let edited = &sides[side];
            match (shape, side) {
                (Shape::Edited, _) | (Shape::RenamedOnce, 1) => write("f", edited),
                (Shape::RenamedApart, _) => {
                    let to = ["left", "right"][side];
                    git(&["mv", "f", to]);
                    write(to, edited);
                }
                (Shape::RenamedOnce, _) => {
                    git(&["mv", "f", "new"]);
                    write("new", edited);
                }
                (Shape::Directory, 0) => {
                    git(&["mv", "sub", "lib"]);
                    write("lib/f", edited);
                }
                (Shape::Directory, _) => {
                    git(&["mv", "sub/f", "sub/g"]);
                    write("sub/g", edited);
                }
                (Shape::Submodule, _) => link(&submodules[side + 1]),
            }
            // The submodule has no directory, which git would take for removed.
            git(&["add", "-u", "--", ":/", ":!sm"]);
            git(&["commit", "-q", "-m", name]);
        }
        git(&["checkout", "-q", "one"]);
        git(&["merge", "-q", "--no-commit", "-s", "ours", "two"]);
        let id = |side: &usize| git(&["rev-parse", ["one", "two"][*side]]);
        if matches!(shape, Shape::Submodule) {
            match held {
                Held::Parent(side) => link(&submodules[side + 1]),
                Held::Base => link(&submodules[0]),
                Held::ParentId(side) => link(&id(side)),
                Held::Both | Held::Text(_) => link(&submodules[3]),
                Held::Nothing => drop(git(&["rm", "-q", "--cached", "sm"])),
            }
        } else {
            let content = match held {
                Held::Both => Some(text("one", "two")),
                Held::Parent(side) => Some(sides[*side].clone()),
                Held::Base => Some(text("0", "9")),
                Held::ParentId(side) => Some(format!("{}\n", id(side))),
                Held::Text(text) => Some(text.clone()),
                Held::Nothing => None,
            };
            if matches!(shape, Shape::Directory) {
                git(&["rm", "-q", "-f", "lib/f"]);
            }
            let paths = match shape {
                Shape::RenamedApart => &["left", "right"][..],
                _ => &[shape.path()],
            };
            for path in paths {
                match &content {
                    Some(content) => write(path, content),
                    None => drop(std::fs::remove_file(dir.join(path))),
                }
                git(&["add", "-A", "--", ":/", ":!sm"]);
            }
        }
        git(&["commit", "-q", "--allow-empty", "-m", "merge"]);
        write(
            ".git/info/attributes",
            &format!("/{} {driver}\n", shape.path()),
        );
        merged.own_paths()
    }

    /// Every file below `dir` with its content.
    fn every_file(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        for entry in std::fs::read_dir(dir).expect("list a directory") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                files.push((path.clone(), Vec::new()));
                files.extend(every_file(&path));
            } else {
                let bytes = std::fs::read(&path).expect("read a file");
                files.push((path, bytes));
            }
        }
        files.sort();
        files
    }

    /// ER-01, D-44: whatever puts a merge driver on a path, it does not run,
    /// nothing is written in the repository, and the path both parents changed
    /// counts as the merge's own although git's text merge of it is clean.
    /// Control for each: git's own re-merge there runs the driver.
    #[test]
    fn no_configured_driver_runs_and_its_path_counts() {
        if testing::rerun_scrubbed() {
            return;
        }
        type Place = fn(&Merged);
        let attribute: [(&str, Place); 6] = [
            ("the worktree's file", |merged| {
                ok(testing::write(
                    &merged.dir.join(".gitattributes"),
                    b"/f merge=evil\n",
                ));
            }),
            ("the commits' trees", |merged| {
                let file = merged.dir.join(".gitattributes");
                std::fs::remove_file(file).expect("remove the worktree's file");
            }),
            ("info/attributes", |merged| {
                let file = merged.dir.join(".git/info/attributes");
                ok(testing::write(&file, b"/f merge=evil\n"));
            }),
            ("core.attributesFile", |merged| {
                let file = merged.scratch.home.join("attributes");
                ok(testing::write(&file, b"/f merge=evil\n"));
                let file = file.to_str().expect("a UTF-8 path");
                merged.git(
                    &merged.dir,
                    &["config", "--global", "core.attributesFile", file],
                );
            }),
            ("the user's default file", |merged| {
                let file = merged.scratch.home.join(".config/git/attributes");
                ok(testing::write(&file, b"/f merge=evil\n"));
            }),
            ("a built-in driver replaced", |merged| {
                let file = merged.dir.join(".git/info/attributes");
                ok(testing::write(&file, b"/f merge=text\n"));
            }),
        ];
        for (index, (case, place)) in attribute.into_iter().enumerate() {
            // Below, a name with no driver behind it counts as well.
            let in_trees = (case == "the commits' trees").then_some("/f merge=evil\n");
            let name = format!("remerge-driver-{index}");
            let merged = Merged::with_attributes(&name, &[], in_trees);
            let clean: &[&str] = if in_trees.is_some() { &["f"] } else { &[] };
            assert_eq!(merged.own_paths(), clean, "{case}: before");
            let marker = merged.scratch.root.join("marker");
            let driver = format!("touch {}; exit 1", testing::sh_quote(&marker));
            merged.git(&merged.dir, &["config", "merge.evil.driver", &driver]);
            place(&merged);
            if case == "a built-in driver replaced" {
                merged.git(&merged.dir, &["config", "merge.text.driver", &driver]);
            }
            let before = every_file(&merged.dir);
            assert_eq!(merged.own_paths(), ["f"], "{case}");
            assert!(!marker.exists(), "{case}: the driver ran");
            assert!(
                every_file(&merged.dir) == before,
                "{case}: the repository changed"
            );
            let from_trees: &[&str] = if in_trees.is_some() {
                &["--attr-source=HEAD"]
            } else {
                &[]
            };
            merged.plain_remerge(from_trees);
            assert!(marker.exists(), "{case}: control: git runs the driver");
        }
    }

    /// ER-01: `merge.default` puts its driver on every path with no attribute,
    /// and a `merge` attribute takes a path out again.
    #[test]
    fn a_default_driver_counts_every_path_both_parents_changed() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-default", &[]);
        let marker = merged.scratch.root.join("marker");
        let driver = format!("touch {}; exit 1", testing::sh_quote(&marker));
        merged.git(&merged.dir, &["config", "merge.evil.driver", &driver]);
        merged.git(&merged.dir, &["config", "merge.default", "evil"]);
        let attributes = merged.dir.join(".git/info/attributes");
        ok(testing::write(&attributes, b"/f merge\n/axb merge=union\n"));
        let mut expected: Vec<&str> = FILES[2..].to_vec();
        expected.sort_unstable();
        assert_eq!(merged.own_paths(), expected);
        assert!(!marker.exists(), "the driver ran");
    }

    /// RR-01: the same through a merge of two merge bases, where the driver's
    /// result for the bases becomes the base of the outer merge. The judged
    /// merge holds the old stand-in text, its first parent's, or the id of that
    /// parent.
    #[test]
    fn a_driver_path_counts_after_a_merge_of_merge_bases() {
        if testing::rerun_scrubbed() {
            return;
        }
        let mut merged = Merged::new("remerge-criss-cross", &[]);
        let dir = merged.dir.clone();
        let git = |merged: &Merged, args: &[&str]| merged.git(&dir, args);
        // main and side each merge the other's tip, which both are bases of.
        git(&merged, &["checkout", "-q", "side"]);
        git(&merged, &["merge", "-q", "--no-edit", "main~1"]);
        merged.commit("side", Some(5));
        git(&merged, &["checkout", "-q", "main"]);
        merged.commit("main", Some(5));
        git(
            &merged,
            &["merge", "-q", "--no-commit", "-s", "ours", "side"],
        );
        git(&merged, &["commit", "-q", "-m", "criss-cross"]);
        let bases = git(&merged, &["merge-base", "--all", "HEAD^1", "HEAD^2"]);
        assert_eq!(bases.lines().count(), 2, "control: {bases}");
        let attributes = dir.join(".git/info/attributes");
        ok(testing::write(&attributes, b"/f merge=evil\n"));
        for text in [
            "wsx\n".to_owned(),
            git(&merged, &["show", "HEAD^1:f"]),
            format!("{}\n", git(&merged, &["rev-parse", "HEAD^1"])),
        ] {
            ok(testing::write(&dir.join("f"), text.as_bytes()));
            git(
                &merged,
                &[
                    "commit",
                    "-q",
                    "-a",
                    "--amend",
                    "--allow-empty",
                    "--no-edit",
                ],
            );
            let paths = merged.own_paths();
            assert!(paths.contains(&"f".to_owned()), "{text:?}: {paths:?}");
        }
    }

    /// RR-10: the rename settings that decide what git's own re-merge finds
    /// decide what this one does: a file one side renamed and the other changed
    /// merges cleanly with rename detection and conflicts without.
    #[test]
    fn the_rename_settings_are_the_users() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-renames", &[]);
        let dir = &merged.dir;
        merged.git(dir, &["checkout", "-q", "-b", "renamed", "main~1"]);
        for file in ["f", "axb"] {
            merged.git(dir, &["mv", file, &format!("{file}-new")]);
            let text = "0\n1\n2\n3\n4\n5\n6\n7\n8\nrenamed\n".replace("1\n", "main\n");
            ok(testing::write(
                &dir.join(format!("{file}-new")),
                text.as_bytes(),
            ));
        }
        merged.git(dir, &["add", "-A"]);
        merged.git(dir, &["commit", "-q", "-m", "rename"]);
        merged.git(dir, &["checkout", "-q", "-b", "changed", "main~1"]);
        for file in ["f", "axb"] {
            let text = "zero\nmain\n2\n3\n4\n5\n6\n7\n8\n9\n";
            ok(testing::write(&dir.join(file), text.as_bytes()));
        }
        merged.git(dir, &["commit", "-q", "-a", "-m", "change"]);
        merged.git(dir, &["merge", "-q", "--no-edit", "renamed"]);
        let mut seen = Vec::new();
        for (key, value) in [
            ("merge.renames", "true"),
            ("merge.renames", "false"),
            ("diff.renames", "false"),
            ("merge.renameLimit", "1"),
            ("diff.renameLimit", "1"),
        ] {
            merged.git(dir, &["config", key, value]);
            let gits = merged.plain_remerge(&[]);
            merged.git(dir, &["config", "--unset", key]);
            let gits: Vec<&str> = gits.lines().skip(1).collect();
            merged.git(dir, &["config", key, value]);
            assert_eq!(merged.own_paths(), gits, "{key}={value}");
            merged.git(dir, &["config", "--unset", key]);
            seen.push(gits.is_empty());
        }
        assert_eq!(
            seen[..3],
            [true, false, false],
            "control: the settings matter"
        );
        assert!(
            seen[3..].contains(&false),
            "control: a limit matters: {seen:?}"
        );
    }

    /// RR-09, D-47: a submodule both sides moved counts as changed in the merge,
    /// though git, with the submodule checked out, takes the one that is ahead.
    /// Control: git's own re-merge finds nothing there.
    #[test]
    fn a_submodule_both_parents_moved_counts() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-submodule", &[]);
        let dir = merged.dir.clone();
        let sub = dir.join("sm");
        merged.git(&dir, &["init", "-q", "sm"]);
        let mut at = Vec::new();
        for name in ["one", "two", "three"] {
            merged.git(&sub, &["commit", "-q", "--allow-empty", "-m", name]);
            at.push(merged.git(&sub, &["rev-parse", "HEAD"]));
        }
        let moved = |branch: &str, start: &str, id: &str| {
            merged.git(&dir, &["checkout", "-q", "-B", branch, start]);
            let entry = format!("160000,{id},sm");
            merged.git(&dir, &["update-index", "--add", "--cacheinfo", &entry]);
            merged.git(&dir, &["commit", "-q", "-m", branch]);
        };
        moved("fork", "main", &at[0]);
        moved("ahead", "fork", &at[2]);
        moved("behind", "fork", &at[1]);
        merged.git(&dir, &["merge", "-q", "--no-edit", "ahead"]);
        assert_eq!(merged.plain_remerge(&[]), "", "control");
        assert_eq!(merged.own_paths(), ["sm"]);
        // #147: also when git is told to leave its changes out, and in a merge
        // of three, which counts what it changed against its first parent.
        let modules = "[submodule \"sm\"]\n\tpath = sm\n\turl = ./sm\n\tignore = all\n";
        ok(testing::write(&dir.join(".gitmodules"), modules.as_bytes()));
        let shown = ["diff-tree", "-r", "--name-only", "HEAD^1", "HEAD^2"];
        assert_eq!(merged.git(&dir, &shown), "", "control");
        assert_eq!(merged.own_paths(), ["sm"]);
        // Kept from the first parent, it is no difference to git's re-merge.
        let kept = ["commit-tree", "-m", "kept", "-p", "HEAD^1", "-p", "HEAD^2"];
        let kept = merged.git(&dir, &[&kept[..], &["HEAD^1^{tree}"]].concat());
        let kept = ok(testing::object_id(&merged.scratch, &dir, &kept));
        let paths = merged.own_paths_in(&dir, merged.scratch.env.clone(), &kept);
        assert_eq!(
            paths.map_err(|err| err.to_string()),
            Ok(vec!["sm".to_owned()])
        );
        let three = ["-p", "behind^1", "-p", "ahead", "-p", "main"];
        let octopus = [&["commit-tree", "-m", "three", "ahead^{tree}"], &three[..]].concat();
        let octopus = merged.git(&dir, &octopus);
        let octopus = ok(testing::object_id(&merged.scratch, &dir, &octopus));
        let paths = merged.own_paths_in(&dir, merged.scratch.env.clone(), &octopus);
        assert_eq!(
            paths.map_err(|err| err.to_string()),
            Ok(vec!["sm".to_owned()])
        );
    }

    /// RR-05: each entry of a list of alternates is read by itself, as git reads
    /// it: a quoted one may hold a colon, a comment and an empty entry name
    /// nothing, and a quote that does not end is part of a plain path.
    #[test]
    fn alternates_are_read_one_by_one() {
        for (list, paths) in [
            ("", &[][..]),
            ("a:/b c", &["a", "/b c"]),
            (":a::b:", &["a", "b"]),
            (r#""/a:b":c"#, &["/a:b", "c"]),
            (r#"c:"\"q\\":d"#, &["c", r#""q\"#, "d"]),
            (r##"#a:b:"#c":#"d":e"##, &["b", "#c", "e"]),
            (r#""a:b"#, &[r#""a"#, "b"]),
            (r#"a"b:c"#, &[r#"a"b"#, "c"]),
        ] {
            let read = alternates(list.as_bytes());
            let paths: Vec<Vec<u8>> = paths.iter().map(|path| path.as_bytes().to_vec()).collect();
            assert_eq!(read, paths, "{list}");
        }
    }

    /// ER-01: a driver's path is matched as that path alone, whatever its name
    /// means in an attributes file: `a*b` with a driver leaves `axb` to the
    /// text merge, and `sub/[f]` leaves `sub/f`.
    #[test]
    fn a_driver_counts_exactly_its_own_path() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-names", &[]);
        let attributes = merged.dir.join(".git/info/attributes");
        for file in FILES {
            ok(testing::write(&attributes, b"* merge=evil\n"));
            let mut rest = String::from("* merge=evil\n");
            for other in FILES.iter().filter(|other| **other != file) {
                let mut pattern = String::from("/");
                for ch in other.chars() {
                    if "*?[\\".contains(ch) {
                        pattern.push('\\');
                    }
                    pattern.push(ch);
                }
                let quoted = pattern
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('\n', "\\n");
                rest.push_str(&format!("\"{quoted}\" merge\n"));
            }
            ok(testing::write(&attributes, rest.as_bytes()));
            assert_eq!(merged.own_paths(), [file]);
        }
    }

    /// ER-01: a path whose attributes line git would skip for its length still
    /// counts, with every other path both parents changed.
    #[test]
    fn a_path_too_long_for_an_attributes_line_counts_with_every_other() {
        let long = [vec![b'd'; 2100], b"/f".to_vec()].concat();
        let text = super::attributes(&[
            (b"g".to_vec(), super::Driver::Union),
            (long, super::Driver::Other),
        ]);
        assert_eq!(String::from_utf8_lossy(&text), "* merge=wsx-conflict\n");
    }

    /// ER-01: no filter runs either, with `merge.renormalize` on, which makes
    /// git's own re-merge run them.
    #[test]
    fn no_configured_filter_runs() {
        if testing::rerun_scrubbed() {
            return;
        }
        for kind in ["clean", "process"] {
            let merged = Merged::new(&format!("remerge-filter-{kind}"), &[]);
            let marker = merged.scratch.root.join("marker");
            let filter = format!("touch {}; cat", testing::sh_quote(&marker));
            merged.git(&merged.dir, &["config", "merge.renormalize", "true"]);
            merged.git(
                &merged.dir,
                &["config", &format!("filter.evil.{kind}"), &filter],
            );
            merged.git(&merged.dir, &["config", "filter.evil.smudge", &filter]);
            let attributes = merged.dir.join(".git/info/attributes");
            ok(testing::write(&attributes, b"* filter=evil\n"));
            let before = every_file(&merged.dir);
            assert_eq!(merged.own_paths(), Vec::<String>::new(), "{kind}");
            assert!(!marker.exists(), "{kind}: the filter ran");
            assert!(
                every_file(&merged.dir) == before,
                "{kind}: the repository changed"
            );
            let _ = testing::git(
                &merged.scratch,
                &merged.dir,
                ["diff-tree", "--remerge-diff", "-r", "--name-only", "HEAD"],
            );
            assert!(marker.exists(), "{kind}: control: git runs the filter");
        }
    }

    /// The re-merge finds the objects wherever the repository keeps them, and
    /// says what git's own re-merge says: a linked worktree, a bare
    /// repository, one that borrows its objects from another, one with SHA-256
    /// ids, and object directories the environment names, one of them relative.
    #[test]
    fn the_answer_is_the_same_wherever_the_objects_are() {
        if testing::rerun_scrubbed() {
            return;
        }
        for (name, init) in [
            ("remerge-stores", &[][..]),
            ("remerge-sha256", &["--object-format=sha256"][..]),
        ] {
            let merged = Merged::new(name, init);
            merged.edit_the_merge();
            assert!(merged.plain_remerge(&[]).ends_with("\nf"), "control");
            let root = merged.scratch.root.clone();
            merged.git(
                &merged.dir,
                &["worktree", "add", "-q", "--detach", "../lin:ked"],
            );
            merged.git(&root, &["clone", "-q", "--bare", "repo", "bare.git"]);
            merged.git(&root, &["clone", "-q", "--shared", "repo", "shared"]);
            merged.git(
                &root,
                &["clone", "-q", "--bare", "--shared", "shared", "twice"],
            );
            let env = &merged.scratch.env;
            let head = merged.head();
            for place in ["repo", "lin:ked", "bare.git", "shared", "twice"] {
                let paths = merged.own_paths_in(&root.join(place), env.clone(), &head);
                assert_eq!(
                    paths.map_err(|err| err.to_string()),
                    Ok(vec!["f".to_owned()]),
                    "{place}"
                );
            }

            std::fs::create_dir(root.join("moved")).expect("create a directory");
            std::fs::rename(root.join("repo/.git/objects"), root.join("moved/objects"))
                .expect("move the objects");
            std::fs::create_dir(root.join("repo/.git/objects")).expect("create a directory");
            std::os::unix::fs::symlink("moved/objects", root.join("mo\"v:ed"))
                .expect("link to the objects");
            let moved = root.join("moved/objects").into_os_string();
            for (case, vars) in [
                (
                    "GIT_OBJECT_DIRECTORY",
                    vec![("GIT_OBJECT_DIRECTORY", moved.clone())],
                ),
                (
                    "absolute alternate",
                    vec![("GIT_ALTERNATE_OBJECT_DIRECTORIES", moved)],
                ),
                (
                    "relative alternate after another",
                    vec![(
                        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
                        "/nowhere:../moved/objects".into(),
                    )],
                ),
                (
                    "relative alternate after a quoted one",
                    vec![(
                        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
                        "\"/no:whe\\\"re\":#note:../moved/objects".into(),
                    )],
                ),
                (
                    "quoted relative alternate",
                    vec![(
                        "GIT_ALTERNATE_OBJECT_DIRECTORIES",
                        "../nowhere:\"../mo\\\"v:ed\"".into(),
                    )],
                ),
                (
                    "GIT_OBJECT_DIRECTORY with a colon and a quote",
                    vec![(
                        "GIT_OBJECT_DIRECTORY",
                        root.join("mo\"v:ed").into_os_string(),
                    )],
                ),
            ] {
                let mut env = env.clone();
                env.extend(vars.into_iter().map(|(key, value)| (key.into(), value)));
                let repo = root.join("repo");
                let paths = merged.own_paths_in(&repo, env, &head);
                assert_eq!(
                    paths.map_err(|err| err.to_string()),
                    Ok(vec!["f".to_owned()]),
                    "{case}"
                );
            }
        }
    }

    /// D-29: in a partial clone that lacks a blob the merge needs, the re-merge
    /// fetches nothing and fails with the blob's id, which status reads as
    /// objects that are missing.
    #[test]
    fn a_partial_clone_without_the_blobs_is_told_apart() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-partial", &[]);
        let root = merged.scratch.root.clone();
        merged.git(&merged.dir, &["config", "uploadpack.allowFilter", "true"]);
        let url = format!("file://{}", merged.dir.display());
        let clone = ["clone", "-q", "--bare", "--filter=blob:none", &url, "part"];
        merged.git(&root, &clone);
        let repo = Repo::discover(&root.join("part")).unwrap_or_else(|err| panic!("{err}"));
        let git = Git::for_repo(merged.scratch.env.clone(), &repo).with_lazy_fetch_off();
        let before = every_file(&root.join("part"));
        let failed = repo
            .merge_own_paths(&git, &merged.head())
            .expect_err("the blobs are missing");
        let missing = repo.lacks_object_in_partial_clone(&git, &failed);
        assert!(missing.unwrap_or(false), "{failed}");
        assert!(
            every_file(&root.join("part")) == before,
            "the clone changed"
        );
    }

    /// RR-02, D-46: with lazy fetching on, as in `wsx rm`, git first gets the
    /// blobs in the partial clone, and the answer is that of a whole one. It
    /// asks once for each commit compared with the first parent, not once per
    /// file. Control: a clean merge of these files needs their blobs.
    #[test]
    fn a_partial_clone_that_may_fetch_gets_the_blobs_at_once() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-partial-fetch", &[]);
        merged.edit_the_merge();
        let root = merged.scratch.root.clone();
        for key in ["uploadpack.allowFilter", "uploadpack.allowAnySHA1InWant"] {
            merged.git(&merged.dir, &["config", key, "true"]);
        }
        let url = format!("file://{}", merged.dir.display());
        let clone = ["clone", "-q", "--bare", "--filter=blob:none", &url, "part"];
        merged.git(&root, &clone);
        let trace = root.join("trace.json");
        let mut env = merged.scratch.env.clone();
        env.push(("GIT_TRACE2_EVENT".into(), trace.clone().into()));
        let paths = merged.own_paths_in(&root.join("part"), env, &merged.head());
        assert_eq!(
            paths.map_err(|err| err.to_string()),
            Ok(vec!["f".to_owned()])
        );
        let events = std::fs::read_to_string(&trace).expect("git wrote its trace");
        let fetches = events
            .lines()
            .filter(|line| line.contains(r#""child_start""#) && line.contains(r#""fetch""#))
            .count();
        assert!((1..=2).contains(&fetches), "{fetches} fetches");
    }

    /// D-44: git skips a commit it cannot find without a word, and wsx does not
    /// take that for a commit that changed nothing.
    #[test]
    fn a_commit_git_cannot_find_is_no_empty_change() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-no-commit", &[]);
        let repo = Repo::discover(&merged.dir).unwrap_or_else(|err| panic!("{err}"));
        let git = Git::for_repo(merged.scratch.env.clone(), &repo);
        let side = ok(testing::object_id(&merged.scratch, &merged.dir, "side"));
        let ids = [side, ObjectId::for_test(&"1".repeat(40))];
        for (count, found) in [(1, true), (2, false)] {
            let ids = &ids[..count];
            assert_eq!(repo.changed_paths(&git, ids).is_ok(), found, "{count}");
            assert_eq!(repo.patch_ids(&git, ids, &[]).is_ok(), found, "{count}");
        }
    }

    /// ER-02, D-44: a child that reports an error, or does not name the merge,
    /// gives no answer though it exits 0; a warning changes nothing. Neither a
    /// failure nor the time limit (ER-11) leaves the scratch repository or
    /// anything in the repository behind.
    #[test]
    fn a_child_that_could_not_do_its_work_gives_no_answer() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-failing", &[]);
        let head = merged.head();
        let seen = merged.scratch.root.join("scratch-path");
        let answer = |body: &str| {
            let script = format!(
                "case \"$*\" in *--remerge-diff*) ;; *) exec {} \"$@\" ;; esac\n\
                 printf %s \"$GIT_DIR\" >{}\nmkdir \"$GIT_DIR/objects/tmp_objdir-x\"\n{body}",
                testing::sh_quote(&testing::real_git()),
                testing::sh_quote(&seen),
            );
            let env = testing::fake_git(&merged.scratch, &script);
            let repo = Repo::discover(&merged.dir).unwrap_or_else(|err| panic!("{err}"));
            let git = Git::for_repo(env, &repo).with_deadline(Duration::from_secs(2));
            let before = every_file(&merged.dir);
            let paths = repo.merge_own_paths(&git, &head);
            assert!(
                every_file(&merged.dir) == before,
                "{body}: the repository changed"
            );
            let scratch = std::fs::read_to_string(&seen).expect("the child's git dir");
            assert!(!Path::new(&scratch).exists(), "{body}: {scratch} is left");
            assert!(
                !Path::new(&scratch).starts_with(&merged.dir),
                "{body}: {scratch}"
            );
            paths
        };
        let named = format!("printf '{head}\\0'");
        assert_eq!(answer(&named).expect("control"), Vec::<Vec<u8>>::new());
        let warned = answer(&format!("{named}; echo 'warning: slow' >&2"));
        assert_eq!(
            warned.expect("a warning is no failure"),
            Vec::<Vec<u8>>::new()
        );
        for report in [
            "error: unable to create temporary object directory",
            "fatal: no",
        ] {
            let reported = answer(&format!("{named}; echo '{report}' >&2"));
            assert!(
                matches!(
                    &reported,
                    Err(Error::GitFailed {
                        status: Some(0),
                        ..
                    })
                ),
                "{report}: {reported:?}"
            );
        }
        let silent = answer(":");
        assert!(
            matches!(silent, Err(Error::GitBadOutput { .. })),
            "{silent:?}"
        );
        let slow = answer("exec sleep 30");
        assert!(matches!(slow, Err(Error::GitTimedOut { .. })), "{slow:?}");
    }

    /// RR-01, TR-01, TR-02, D-48: a file whose content is not git's text or union
    /// merge to do counts when both parents changed it, edited or renamed, and
    /// so does a submodule both moved, whatever the merge holds: git's text
    /// merge, a parent's or the base's content, a parent's id, the text the
    /// stand-in driver once left, nothing, or anything else. Control: without a
    /// driver a file in git's text merge does not.
    #[test]
    fn a_path_both_parents_changed_counts_whatever_the_merge_holds() {
        // Outside the property, which would run itself again for each case.
        if testing::rerun_scrubbed() {
            return;
        }
        const DRIVERS: [&str; 3] = ["merge=evil", "merge=binary", "-merge"];
        let counts = |shape: Shape, held: &Held, driver: &str| {
            let paths = paths_of(shape, held, driver);
            assert!(
                paths.iter().any(|path| path == shape.path()),
                "{shape:?}, {held:?}, {driver}: {paths:?}"
            );
        };
        for (at, shape) in SHAPES.into_iter().enumerate() {
            let paths = paths_of(shape, &Held::Both, "merge");
            let submodule = matches!(shape, Shape::Submodule);
            let found = paths.iter().any(|path| path == shape.path());
            assert_eq!(found, submodule, "control: {shape:?}: {paths:?}");
            for (nth, held) in [
                Held::Both,
                Held::Parent(0),
                Held::Parent(1),
                Held::Base,
                Held::ParentId(0),
                Held::ParentId(1),
                Held::Text("wsx\n".to_owned()),
                Held::Nothing,
            ]
            .iter()
            .enumerate()
            {
                counts(shape, held, DRIVERS[(at + nth) % DRIVERS.len()]);
            }
        }
        let config = Config {
            // Each case is some thirty git children.
            cases: 16,
            failure_persistence: None,
            ..Config::default()
        };
        let mut runner = proptest::test_runner::TestRunner::new(config);
        let any = (
            prop::sample::select(&SHAPES[..]),
            prop::sample::select(&DRIVERS[..]),
            "[ -~\n]{0,12}",
        );
        let ran = runner.run(&any, |(shape, driver, text)| {
            counts(shape, &Held::Text(text), driver);
            Ok(())
        });
        ran.unwrap_or_else(|err| panic!("{err}"));
    }

    /// D-48: a file with a driver that both sides removed counts only when each
    /// side also added one, since it may then have been renamed on both.
    #[test]
    fn a_path_both_parents_removed_counts_beside_added_ones() {
        if testing::rerun_scrubbed() {
            return;
        }
        for (added, expected) in [(&["one"][..], &[][..]), (&["one", "two"], &["f"])] {
            let merged = Merged::new("remerge-removed", &[]);
            let dir = &merged.dir;
            let attributes = dir.join(".git/info/attributes");
            ok(testing::write(&attributes, b"* merge=evil\n"));
            for side in ["one", "two"] {
                merged.git(dir, &["checkout", "-q", "-b", side, "main~1"]);
                merged.git(dir, &["rm", "-q", "f"]);
                if added.contains(&side) {
                    ok(testing::write(&dir.join(side), side.as_bytes()));
                    merged.git(dir, &["add", side]);
                }
                merged.git(dir, &["commit", "-q", "-m", side]);
            }
            merged.git(dir, &["merge", "-q", "--no-ff", "--no-edit", "one"]);
            assert_eq!(merged.own_paths(), expected, "{added:?}");
        }
    }

    /// D-48: with two merge bases a submodule counts when each parent has what
    /// one of the bases has, so that neither changed it against both.
    #[test]
    fn a_submodule_counts_against_any_of_several_merge_bases() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-submodule-bases", &[]);
        let dir = &merged.dir;
        for (branch, digit) in [("x", "a"), ("y", "b")] {
            merged.git(dir, &["checkout", "-q", "-b", branch, "main"]);
            let entry = format!("160000,{},sm", digit.repeat(40));
            merged.git(dir, &["update-index", "--add", "--cacheinfo", &entry]);
            merged.git(dir, &["commit", "-q", "-m", branch]);
        }
        let keep = ["merge", "-q", "--no-edit", "-s", "ours"];
        for (branch, start, with) in [("p1", "x", "y"), ("p2", "y", "x")] {
            merged.git(dir, &["checkout", "-q", "-b", branch, start]);
            merged.git(dir, &[&keep[..], &[with]].concat());
        }
        merged.git(dir, &["checkout", "-q", "p1"]);
        merged.git(dir, &[&keep[..], &["p2"]].concat());
        let bases = merged.git(dir, &["merge-base", "--all", "HEAD^1", "HEAD^2"]);
        assert_eq!(bases.lines().count(), 2, "control: {bases}");
        assert_eq!(merged.own_paths(), ["sm"]);
    }

    /// A `blob:none` clone of the repository of `merged`, whose fetches run
    /// `before`, shell commands, on the other side first.
    fn partial_clone(merged: &Merged, before: &str) -> PathBuf {
        let root = &merged.scratch.root;
        for key in ["uploadpack.allowFilter", "uploadpack.allowAnySHA1InWant"] {
            merged.git(&merged.dir, &["config", key, "true"]);
        }
        let url = format!("file://{}", merged.dir.display());
        let clone = ["clone", "-q", "--bare", "--filter=blob:none", &url, "part"];
        merged.git(root, &clone);
        let part = root.join("part");
        let upload = format!("{before}; git-upload-pack");
        merged.git(&part, &["config", "remote.origin.uploadpack", &upload]);
        part
    }

    /// TR-04: the fetch of the blobs may take longer than a local git child, and
    /// what stopped it is the error when the re-merge then fails. Control: the
    /// re-merge's own error, without a fetch, names the blob alone.
    #[test]
    fn a_slow_or_failing_fetch_of_the_blobs_is_told() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-slow-fetch", &[]);
        merged.edit_the_merge();
        let part = partial_clone(&merged, "exit 1");
        let failed = merged
            .own_paths_in(&part, merged.scratch.env.clone(), &merged.head())
            .expect_err("nothing can be fetched");
        let text = failed.to_string();
        assert!(text.contains("--numstat"), "{text}");
        assert!(text.contains("promisor remote"), "{text}");

        merged.git(
            &part,
            &[
                "config",
                "remote.origin.uploadpack",
                "sleep 3; git-upload-pack",
            ],
        );
        let repo = Repo::discover(&part).unwrap_or_else(|err| panic!("{err}"));
        let limit = Duration::from_secs(2);
        let git = Git::for_repo(merged.scratch.env.clone(), &repo).with_deadline(limit);
        let [head, ours, theirs] = ["HEAD", "HEAD^1", "HEAD^2"]
            .map(|rev| ok(testing::object_id(&merged.scratch, &merged.dir, rev)));
        let stopped = repo.obtain_merge_objects(&git, &head, [&ours, &theirs], limit);
        assert!(
            matches!(stopped, Err(Error::GitTimedOut { after, .. }) if after == limit),
            "{stopped:?}"
        );
        let paths = repo.merge_own_paths(&git, &head);
        assert_eq!(
            paths.map_err(|err| err.to_string()),
            Ok(vec![b"f".to_vec()])
        );
    }

    /// FR-06: a failure after the fetch failed that no missing object explains
    /// is told as it is.
    #[test]
    fn a_failed_fetch_hides_no_other_failure() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-other-failure", &[]);
        merged.edit_the_merge();
        let tried = merged.scratch.root.join("tried");
        let tell = format!("echo tried >> {}; exit 1", testing::sh_quote(&tried));
        let part = partial_clone(&merged, &tell);
        // The error names an object that is here, and whether it is cannot be
        // asked.
        let body = format!(
            "case \"$*\" in\n\
             *check-attr*) echo 'no attributes today for {}' >&2; exit 1;;\n\
             *batch-check*) exit 1;;\n\
             esac\n\
             exec {} \"$@\"",
            merged.head(),
            testing::sh_quote(&testing::real_git())
        );
        let env = testing::fake_git(&merged.scratch, &body);
        let failed = merged
            .own_paths_in(&part, env, &merged.head())
            .expect_err("the attributes cannot be read");
        let text = failed.to_string();
        assert!(text.contains("no attributes today"), "{text}");
        assert!(tried.exists(), "control: the fetch was tried and failed");
        let calls = testing::fake_git_log(&merged.scratch);
        assert!(
            calls.iter().any(|call| call.contains("--batch-check")),
            "control: the object was asked for: {calls:#?}"
        );
    }

    /// FR-07: the fetch `merge_own_paths` makes asks for nothing on the
    /// terminal, though the user's environment allows it.
    #[test]
    fn the_fetch_of_the_blobs_never_prompts() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-prompt", &[]);
        merged.edit_the_merge();
        let seen = merged.scratch.root.join("seen");
        let tell = format!(
            "echo \"${{GIT_TERMINAL_PROMPT-unset}}\" >> {}",
            testing::sh_quote(&seen)
        );
        let part = partial_clone(&merged, &tell);
        let mut env = merged.scratch.env.clone();
        env.retain(|(key, _)| key != "GIT_TERMINAL_PROMPT");
        env.push(("GIT_TERMINAL_PROMPT".into(), "1".into()));
        let plain = ok(testing::git_in_env(&env, &part, ["fetch", "-q", "origin"]));
        assert!(plain.status.success(), "control: a plain fetch");
        let told = std::fs::read_to_string(&seen).expect("the plain fetch told");
        assert_eq!(told, "1\n", "control: the variable reaches the other side");
        std::fs::remove_file(&seen).expect("remove what it told");
        let paths = merged.own_paths_in(&part, env, &merged.head());
        assert_eq!(
            paths.map_err(|err| err.to_string()),
            Ok(vec!["f".to_owned()])
        );
        let seen = std::fs::read_to_string(&seen).expect("the clone fetched");
        assert!(
            !seen.is_empty() && seen.lines().all(|line| line == "0"),
            "{seen}"
        );
    }

    /// TR-06: the blobs of a merge base are fetched too when only a pair of
    /// bases leads to it whose second one was already known. The parents have
    /// the bases `b1`, `b2` and `b3`; `b2` and `b3` have `c1`, `b1` and `b3`
    /// have `c2` and `c1`, and only those two lead to `root`.
    #[test]
    fn every_pair_of_merge_bases_is_walked() {
        if testing::rerun_scrubbed() {
            return;
        }
        let merged = Merged::new("remerge-base-pairs", &[]);
        let dir = &merged.dir;
        let mut epoch = merged.epoch;
        let mut commit = |name: &str, parents: &[&str]| {
            ok(testing::write(
                &dir.join("f"),
                format!("{name}\n").as_bytes(),
            ));
            merged.git(dir, &["add", "f"]);
            let tree = merged.git(dir, &["write-tree"]);
            let mut args = vec!["commit-tree", "-m", name, &tree];
            args.extend(parents.iter().flat_map(|parent| ["-p", parent]));
            epoch += TICK;
            let env = testing::dated(&merged.scratch.env, epoch);
            let made = ok(testing::git_in_env(&env, dir, args));
            assert!(made.status.success(), "commit-tree {name}");
            let id = String::from_utf8(made.stdout).expect("an id");
            merged.git(dir, &["tag", name, id.trim_end()]);
        };
        commit("root", &[]);
        commit("c1", &["root"]);
        commit("c2", &["root"]);
        commit("b3", &["c1", "c2"]);
        commit("b2", &["c1"]);
        commit("b1", &["c2", "c1"]);
        commit("ours", &["b1", "b2", "b3"]);
        commit("theirs", &["b1", "b2", "b3"]);
        commit("merge", &["ours", "theirs"]);
        let bases = |one: &str, other: &str| {
            let found = merged.git(dir, &["merge-base", "--all", one, other]);
            let named = ["b1", "b2", "b3", "c1", "c2", "root"];
            let ids = named.map(|name| (merged.git(dir, &["rev-parse", name]), name));
            let name = |id: &str| ids.iter().find(|(known, _)| known == id).expect("known").1;
            found.lines().map(name).collect::<Vec<_>>()
        };
        assert_eq!(bases("ours", "theirs"), ["b1", "b2", "b3"], "control");
        assert_eq!(bases("b2", "b3"), ["c1"], "control");
        assert_eq!(bases("b1", "b3"), ["c2", "c1"], "control");
        let part = partial_clone(&merged, ":");
        let merge = ok(testing::object_id(&merged.scratch, dir, "merge"));
        let paths = merged.own_paths_in(&part, merged.scratch.env.clone(), &merge);
        let mut env = merged.scratch.env.clone();
        env.push(("GIT_NO_LAZY_FETCH".into(), "1".into()));
        let here = testing::git_in_env(&env, &part, ["cat-file", "-e", "root:f"]);
        assert!(
            ok(here).status.success(),
            "root's blob is not here: {paths:?}"
        );
        assert_eq!(
            paths.map_err(|err| err.to_string()),
            Ok(vec!["f".to_owned()])
        );
    }

    proptest! {
        // No failure file: the container mounts the checkout read-only.
        #![proptest_config(Config {
            cases: PROPERTY_CASES,
            failure_persistence: None,
            ..Config::default()
        })]

        /// D-44: a listing gives exactly the paths it holds when it names every
        /// commit asked for in turn and is whole, and no answer when one of
        /// them is left out or the end is cut off, so no failed read reads as
        /// "no path".
        #[test]
        fn a_listing_without_each_id_is_no_answer(
            commits in prop::collection::vec(prop::collection::vec("[a-f0-9/]{1,8}", 0..4), 1..5),
            dropped in any::<prop::sample::Index>(),
            cut in any::<prop::sample::Index>(),
        ) {
            let ids: Vec<ObjectId> = (1..=commits.len())
                .map(|index| ObjectId::for_test(&format!("{index:040x}")))
                .collect();
            let listing = |skipped: Option<usize>| -> Vec<u8> {
                let records = ids.iter().zip(&commits).enumerate();
                records
                    .filter(|(index, _)| Some(*index) != skipped)
                    .flat_map(|(_, (id, paths))| std::iter::once(id.to_string()).chain(paths.clone()))
                    .flat_map(|record| [record.as_bytes(), b"\0"].concat())
                    .collect()
            };
            let whole = listing(None);
            let expected = commits.iter().flatten().map(|path| path.clone().into_bytes()).collect();
            prop_assert_eq!(named_paths(&whole, &ids), Ok(expected));
            let skipped = dropped.index(ids.len());
            prop_assert!(named_paths(&listing(Some(skipped)), &ids).is_err());
            let kept = cut.index(whole.len());
            if kept == 0 || whole[kept - 1] != 0 {
                prop_assert!(named_paths(&whole[..kept], &ids).is_err());
            }
        }

        /// The attribute of each path is read only from an answer for exactly
        /// the paths asked about.
        #[test]
        fn attributes_answer_exactly_the_paths(
            answers in prop::collection::vec(("[a-z]{1,4}", "[a-z]{1,4}"), 1..5),
            dropped in any::<prop::sample::Index>(),
        ) {
            let text = |answers: &[(String, String)]| -> Vec<u8> {
                let line = |(path, value): &(String, String)| format!("{path}\0merge\0{value}\0");
                answers.iter().map(line).collect::<String>().into_bytes()
            };
            let paths: String = answers.iter().map(|(path, _)| format!("{path}\0")).collect();
            let values = answers.iter().map(|(_, value)| value.clone().into_bytes()).collect();
            prop_assert_eq!(attribute_values(&text(&answers), paths.as_bytes()), Some(values));
            let mut fewer = answers.clone();
            fewer.remove(dropped.index(answers.len()));
            prop_assert_eq!(attribute_values(&text(&fewer), paths.as_bytes()), None);
        }
    }
}
