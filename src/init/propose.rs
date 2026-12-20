//! The manifest `wsx init` proposes from its `--only` and `--modified`
//! declarations or an edited manifest file, and the declarations it cannot
//! accept (D-06, D-07, D-08, D-10, D-11, D-25).
//!
//! `build` turns the declarations into manifest lines in a fixed order and
//! parses the bytes back; `from_manifest` reads an edited file line by line; `judge` names every declaration that is wrong
//! for the branches, from the problems `check::evaluate` finds in the
//! candidate model and the tree diff, so init judges by check's rules.

use crate::check::{Problem, ProblemKind};
use crate::cli::commands::{MODIFIED_FLAG, ONLY_FLAG};
use crate::git::{ChangeKind, TreeChange, c_quote};
use crate::model::manifest::{
    self, Entry, EntryKind, Manifest, ParseError, Problem as ManifestProblem, covers, encode_path,
};

use super::UsageProblem;

/// The paths the user declared, each list in argv order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Declarations {
    /// Every `--only` value.
    pub only: Vec<Vec<u8>>,
    /// Every `--modified` value.
    pub modified: Vec<Vec<u8>>,
}

/// The proposed manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Proposal {
    /// One entry per declaration: `only` entries first, then `modified`
    /// ones, each by path bytes, numbered and written as their lines are.
    pub entries: Vec<Entry>,
    /// The manifest's bytes: one line per entry, the keyword, one space,
    /// the path as `encode_path` writes it, and LF.
    pub bytes: Vec<u8>,
    /// What `manifest::parse` makes of `bytes`.
    pub parsed: Result<Manifest, ParseError>,
    /// Each line of an edited manifest that does not parse alone, numbered
    /// as in the file; always empty for a proposal `build` writes.
    pub refused: Vec<ParseError>,
}

/// Why a declaration cannot be accepted. An entry is reported under the
/// first per-entry kind of `judge`'s precedence; `TooLarge` and `RoundTrip`
/// concern the proposal as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InvalidKind {
    /// An `only` entry whose path the integration branch carries: it would
    /// hide shared paths from every shared branch (D-07).
    HidesSharedPath,
    /// A `modified` entry whose path is not a path the workspace branch
    /// changes, retypes or deletes (D-25).
    NotAChangedPath,
    /// An entry a built-in personal path already covers.
    RedundantBuiltin,
    /// The proposal does not read back as its entries.
    RoundTrip,
    /// An `only` entry that covers no path the branches differ at (D-08).
    CoversNothing,
    /// An exact repeat of an earlier entry, or an `only` entry another
    /// `only` entry covers (D-08).
    Redundant,
    /// A `modified` entry an `only` entry covers, or that covers one (D-08).
    Overlap,
    /// A `shared` entry, which init never proposes (INIT-02, D-10).
    SharedEntry,
    /// The proposal is longer than a manifest may be (64 KiB).
    TooLarge,
    /// A line of an edited manifest that does not parse (D-10, D-11).
    Unparsable,
}

impl InvalidKind {
    /// The kind's name as the JSON output writes it.
    pub fn name(self) -> &'static str {
        match self {
            InvalidKind::HidesSharedPath => "hides_shared_path",
            InvalidKind::NotAChangedPath => "not_a_changed_path",
            InvalidKind::RedundantBuiltin => "redundant_builtin",
            InvalidKind::RoundTrip => "round_trip",
            InvalidKind::CoversNothing => "covers_nothing",
            InvalidKind::Redundant => "redundant",
            InvalidKind::Overlap => "overlap",
            InvalidKind::SharedEntry => "shared_entry",
            InvalidKind::TooLarge => "too_large",
            InvalidKind::Unparsable => "unparsable",
        }
    }
}

/// One declaration init cannot accept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Invalid {
    /// Why.
    pub kind: InvalidKind,
    /// The entry it concerns, or `None` for the proposal as a whole.
    pub entry: Option<Entry>,
    /// What is wrong, for prose.
    pub detail: String,
    /// For `HidesSharedPath`, the first paths the entry would hide, in the
    /// integration tree's order; empty otherwise.
    pub hidden: Vec<Vec<u8>>,
    /// How many paths the entry would hide in all.
    pub hidden_total: usize,
}

/// The paths of the integration tree an entry path covers: the first ones,
/// and how many in all.
pub(crate) type Hidden<'a> = dyn Fn(&[u8]) -> (Vec<Vec<u8>>, usize) + 'a;

/// `raw` in git's C-style quoting, for prose.
fn quoted(raw: &[u8]) -> String {
    String::from_utf8_lossy(&c_quote(raw)).into_owned()
}

/// `values` of `flag`, each normalized as a manifest path, sorted by bytes;
/// a value that does not normalize is a usage error naming the flag, the
/// value and the problem.
fn normalized(flag: &str, values: &[Vec<u8>]) -> Result<Vec<Vec<u8>>, UsageProblem> {
    let mut paths = values
        .iter()
        .map(|value| {
            manifest::normalize_path(value).map_err(|problem| {
                UsageProblem(format!(
                    "{flag} takes a path a manifest line can hold, got {}: {problem}",
                    quoted(value)
                ))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort();
    Ok(paths)
}

/// The proposal `declarations` give.
pub(crate) fn build(declarations: &Declarations) -> Result<Proposal, UsageProblem> {
    let only = normalized(ONLY_FLAG, &declarations.only)?;
    let modified = normalized(MODIFIED_FLAG, &declarations.modified)?;
    let mut entries = Vec::with_capacity(only.len() + modified.len());
    let mut bytes = Vec::new();
    let kinds = only
        .into_iter()
        .map(|path| (EntryKind::Only, path))
        .chain(modified.into_iter().map(|path| (EntryKind::Modified, path)));
    for (kind, path) in kinds {
        let text = [kind.keyword().as_bytes(), b" ", &encode_path(&path)].concat();
        bytes.extend_from_slice(&text);
        bytes.push(b'\n');
        entries.push(Entry {
            kind,
            path,
            line: entries.len() + 1,
            text,
        });
    }
    let parsed = manifest::parse(&bytes);
    Ok(Proposal {
        entries,
        bytes,
        parsed,
        refused: Vec::new(),
    })
}

/// The proposal an edited manifest file `bytes` gives (D-10, D-21): the file
/// is split at LF and each line parsed alone by `manifest::parse`, so every
/// line that parses is an entry, in file order with its own number, and
/// every line that does not is kept in `refused` with its number; comments
/// and empty lines yield nothing. `bytes` is the file verbatim, so the
/// user's comments and order survive [auto], and `parsed` is the whole-file
/// parse, which readiness still needs. A path starting with `-`, which no
/// flag can carry, is an entry like any other.
pub(crate) fn from_manifest(bytes: &[u8]) -> Proposal {
    let mut entries = Vec::new();
    let mut refused = Vec::new();
    for (index, text) in bytes.split(|byte| *byte == b'\n').enumerate() {
        let line = index + 1;
        match manifest::parse(text) {
            Ok(parsed) => entries.extend(
                parsed
                    .entries
                    .into_iter()
                    .map(|entry| Entry { line, ..entry }),
            ),
            Err(err) => refused.push(ParseError { line, ..err }),
        }
    }
    Proposal {
        entries,
        bytes: bytes.to_vec(),
        parsed: manifest::parse(bytes),
        refused,
    }
}

/// How a run's proposal differs from the workspace tip's manifest (D-29):
/// the entries only one side has, each compared by kind and normalized
/// path, never by line number, comment or order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ManifestDifference {
    /// The tip manifest's entries the proposal lacks, by path bytes, then
    /// kind.
    pub tip_only: Vec<Entry>,
    /// The proposal's entries the tip's manifest lacks, in the same order.
    pub proposal_only: Vec<Entry>,
}

impl ManifestDifference {
    /// Every path either side alone has, by bytes, each once.
    pub fn paths(&self) -> Vec<Vec<u8>> {
        let mut paths: Vec<Vec<u8>> = self
            .tip_only
            .iter()
            .chain(&self.proposal_only)
            .map(|entry| entry.path.clone())
            .collect();
        paths.sort();
        paths.dedup();
        paths
    }
}

/// The entries of `side` whose kind and path `other` has no entry with,
/// each once, by path bytes and then kind.
fn missing_from(side: &[Entry], other: &[Entry]) -> Vec<Entry> {
    let mut found: Vec<Entry> = side
        .iter()
        .filter(|entry| {
            !other
                .iter()
                .any(|theirs| theirs.kind == entry.kind && theirs.path == entry.path)
        })
        .cloned()
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path).then_with(|| a.kind.cmp(&b.kind)));
    found.dedup_by(|a, b| a.kind == b.kind && a.path == b.path);
    found
}

/// How the entries of `proposal` differ from those of the tip's manifest
/// `tip` as sets (D-29), or `None` when they are equal. Both sides hold
/// normalized paths: `manifest::parse` and `build` strip a trailing `/`.
pub(crate) fn difference(tip: &[Entry], proposal: &[Entry]) -> Option<ManifestDifference> {
    let found = ManifestDifference {
        tip_only: missing_from(tip, proposal),
        proposal_only: missing_from(proposal, tip),
    };
    (!found.tip_only.is_empty() || !found.proposal_only.is_empty()).then_some(found)
}

/// One `unparsable` declaration, with no entry, for each line of an edited
/// manifest that does not parse alone, in file order (D-10, D-11).
pub(crate) fn unparsable(proposal: &Proposal) -> Vec<Invalid> {
    proposal
        .refused
        .iter()
        .map(|err| Invalid {
            kind: InvalidKind::Unparsable,
            entry: None,
            detail: err.to_string(),
            hidden: Vec::new(),
            hidden_total: 0,
        })
        .collect()
}

/// Every declaration of `proposal` init cannot accept, each entry once and
/// in proposal order, then any problem of the proposal as a whole (D-11):
/// `changes` is the diff from the integration tip to the workspace tip,
/// `problems` what `check::evaluate` found in the candidate model, and
/// `hidden` lists the integration tree's paths an entry path covers (the
/// first ones and the total).
///
/// The rules run on `proposal.entries`, not on the parsed manifest, so every
/// problem shows even where `manifest::parse` stops at the first. An entry
/// takes the first kind that applies, in this order (D-07, D-08, D-25):
/// `shared_entry`, `hides_shared_path`, `not_a_changed_path`, `overlap`,
/// `redundant`, `redundant_builtin`, `covers_nothing`. Then, with no entry:
/// `unparsable` for each refused line of an edited manifest, in file order,
/// its detail `line N: MESSAGE`; `too_large` when the proposal is over the
/// manifest limit; and `round_trip` when it does not read back as its
/// entries for any other reason than an only/other overlap, which the
/// entries' own kinds report, or a refused line, which `unparsable` does.
pub(crate) fn judge(
    proposal: &Proposal,
    changes: &[TreeChange],
    problems: &[Problem],
    hidden: &Hidden<'_>,
) -> Vec<Invalid> {
    let mut invalid: Vec<Invalid> = proposal
        .entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| judge_entry(proposal, index, entry, changes, problems, hidden))
        .collect();
    let whole = |kind: InvalidKind, detail: String| Invalid {
        kind,
        entry: None,
        detail,
        hidden: Vec::new(),
        hidden_total: 0,
    };
    invalid.extend(unparsable(proposal));
    match &proposal.parsed {
        Err(err) => match err.problem {
            ManifestProblem::Overlap { .. } => {}
            ManifestProblem::TooLarge { .. } => invalid.push(whole(
                InvalidKind::TooLarge,
                format!("the proposed manifest is too large: {err}"),
            )),
            // The whole parse stops at the first refused line, which
            // `unparsable` already reports.
            _ if !proposal.refused.is_empty() => {}
            _ => invalid.push(whole(
                InvalidKind::RoundTrip,
                format!("the proposed manifest does not parse: {err}"),
            )),
        },
        Ok(parsed) if parsed.entries != proposal.entries => invalid.push(whole(
            InvalidKind::RoundTrip,
            "the proposed manifest does not read back as the declared paths".to_owned(),
        )),
        Ok(_) => {}
    }
    invalid
}

/// The one thing wrong with `entry`, the `index`th of `proposal`, by
/// `judge`'s precedence, or `None` when it is valid.
fn judge_entry(
    proposal: &Proposal,
    index: usize,
    entry: &Entry,
    changes: &[TreeChange],
    problems: &[Problem],
    hidden: &Hidden<'_>,
) -> Option<Invalid> {
    let line = String::from_utf8_lossy(&entry.text).into_owned();
    let named = |other: &Entry| {
        format!(
            "line {}: {}",
            other.line,
            String::from_utf8_lossy(&other.text)
        )
    };
    let one = |kind: InvalidKind, detail: String| {
        Some(Invalid {
            kind,
            entry: Some(entry.clone()),
            detail,
            hidden: Vec::new(),
            hidden_total: 0,
        })
    };
    let problem = |kind: ProblemKind| {
        problems
            .iter()
            .find(|problem| problem.kind == kind && problem.path == entry.path)
    };
    let entries = &proposal.entries;
    if entry.kind == EntryKind::Shared {
        return one(
            InvalidKind::SharedEntry,
            format!("{line} is a shared entry, which init never writes"),
        );
    }
    if entry.kind == EntryKind::Only && problem(ProblemKind::StaleOnly).is_some() {
        let (paths, total) = hidden(&entry.path);
        let mut found = one(
            InvalidKind::HidesSharedPath,
            format!(
                "{line} would hide {total} shared {} the integration branch carries",
                if total == 1 { "path" } else { "paths" }
            ),
        )?;
        found.hidden = paths;
        found.hidden_total = total;
        return Some(found);
    }
    if entry.kind == EntryKind::Modified
        && !changes.iter().any(|change| {
            change.path == entry.path
                && matches!(
                    change.kind,
                    ChangeKind::Modified | ChangeKind::TypeChanged | ChangeKind::Deleted
                )
        })
    {
        return one(
            InvalidKind::NotAChangedPath,
            format!(
                "{line} names no path the workspace branch changes or deletes; \
                 declare the changed file itself"
            ),
        );
    }
    if entry.kind == EntryKind::Modified
        && let Some(only) = entries.iter().find(|other| {
            other.kind == EntryKind::Only
                && (covers(&other.path, &entry.path) || covers(&entry.path, &other.path))
        })
    {
        return one(
            InvalidKind::Overlap,
            format!(
                "{line} overlaps {}; a path cannot be both only and modified",
                named(only)
            ),
        );
    }
    let repeated = entries[..index]
        .iter()
        .find(|other| other.kind == entry.kind && other.path == entry.path);
    let nested = || {
        entries.iter().find(|other| {
            entry.kind == EntryKind::Only
                && other.kind == EntryKind::Only
                && other.path != entry.path
                && covers(&other.path, &entry.path)
        })
    };
    if let Some(other) = repeated.or_else(nested) {
        return one(
            InvalidKind::Redundant,
            format!("{line} is redundant with {}", named(other)),
        );
    }
    if let Some(redundant) = problem(ProblemKind::RedundantBuiltin) {
        return one(
            InvalidKind::RedundantBuiltin,
            redundant.detail.clone().unwrap_or_default(),
        );
    }
    if entry.kind == EntryKind::Only
        && !changes
            .iter()
            .any(|change| covers(&entry.path, &change.path))
    {
        return one(
            InvalidKind::CoversNothing,
            format!("{line} covers no path the branches differ at"),
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::atomic::{AtomicU32, Ordering};

    use proptest::prelude::*;
    use proptest::test_runner::Config;

    use super::{Declarations, Invalid, Proposal, build, difference, from_manifest, judge};
    use crate::check;
    use crate::git::{ChangeKind, ObjectId, TreeChange};
    use crate::init::{Classification, UsageProblem, classify};
    use crate::model::manifest::{Entry, EntryKind, Manifest, Problem, covers, encode_path, parse};
    use crate::model::{DEFAULT_WORKTREE_DIR, Integration, Model};
    use proptest::sample::Index;

    /// The change of `kind` at `path`.
    fn change(kind: ChangeKind, path: &[u8]) -> TreeChange {
        TreeChange {
            kind,
            path: path.to_vec(),
        }
    }

    /// The proposal `entries` give, in their order, each line written as
    /// `build` writes it: how 12-05's `--manifest` path proposes a `shared`
    /// entry, which `Declarations` cannot carry.
    fn proposal_of(entries: &[(EntryKind, &str)]) -> Proposal {
        let mut bytes = Vec::new();
        let mut proposed = Vec::new();
        for (kind, path) in entries {
            let text = [
                kind.keyword().as_bytes(),
                b" ",
                &encode_path(path.as_bytes()),
            ]
            .concat();
            bytes.extend_from_slice(&text);
            bytes.push(b'\n');
            proposed.push(Entry {
                kind: kind.clone(),
                path: path.as_bytes().to_vec(),
                line: proposed.len() + 1,
                text,
            });
        }
        let parsed = parse(&bytes);
        Proposal {
            entries: proposed,
            bytes,
            parsed,
            refused: Vec::new(),
        }
    }

    /// The candidate model `init::run` judges `proposal` in: its entries as
    /// the manifest, the default worktree directory, and ids no test reads.
    fn candidate(proposal: &Proposal) -> Model {
        let tip = ObjectId::for_test("1111111111111111111111111111111111111111");
        Model {
            workspace_branch: b"workspace".to_vec(),
            workspace_tip: ObjectId::for_test("2222222222222222222222222222222222222222"),
            integration: Integration {
                branch: b"develop".to_vec(),
                full_ref: b"refs/remotes/origin/develop".to_vec(),
                tip,
            },
            base_remote: None,
            push_remote: None,
            worktree_dir: DEFAULT_WORKTREE_DIR.to_vec(),
            manifest: Manifest {
                entries: proposal.entries.clone(),
            },
        }
    }

    /// The integration tree's file paths: `unchanged` and every path
    /// `changes` modifies, retypes or deletes.
    fn integration_paths(changes: &[TreeChange], unchanged: &[&[u8]]) -> BTreeSet<Vec<u8>> {
        changes
            .iter()
            .filter(|change| change.kind != ChangeKind::Added)
            .map(|change| change.path.clone())
            .chain(unchanged.iter().map(|path| path.to_vec()))
            .collect()
    }

    /// What `check::carried_only_paths` reads for `model` from a tree of
    /// `integration`'s files: each `only` path no built-in covers that
    /// names a file or a directory of that tree.
    fn carried(model: &Model, integration: &BTreeSet<Vec<u8>>) -> BTreeSet<Vec<u8>> {
        let builtins = model.builtins();
        model
            .manifest
            .entries
            .iter()
            .filter(|entry| entry.kind == EntryKind::Only)
            .filter(|entry| !builtins.iter().any(|builtin| covers(builtin, &entry.path)))
            .filter(|entry| integration.iter().any(|path| covers(&entry.path, path)))
            .map(|entry| entry.path.clone())
            .collect()
    }

    /// `init::run`'s hidden-path lookup over `integration`'s files: the
    /// first `HIDDEN_SHOWN` an entry path covers, in byte order, and the
    /// total.
    fn lookup(integration: &BTreeSet<Vec<u8>>) -> impl Fn(&[u8]) -> (Vec<Vec<u8>>, usize) + '_ {
        move |entry| {
            let paths: Vec<Vec<u8>> = integration
                .iter()
                .filter(|path| covers(entry, path))
                .cloned()
                .collect();
            let total = paths.len();
            (
                paths.into_iter().take(crate::init::HIDDEN_SHOWN).collect(),
                total,
            )
        }
    }

    /// `proposal` judged as `init::run` judges it, between an integration
    /// tree of `unchanged` and the paths `changes` modifies, retypes or
    /// deletes, and a workspace tree `changes` away from it.
    fn judged(proposal: &Proposal, changes: &[TreeChange], unchanged: &[&[u8]]) -> Vec<Invalid> {
        let integration = integration_paths(changes, unchanged);
        let model = candidate(proposal);
        let problems = check::evaluate(&model, changes, &carried(&model, &integration));
        judge(proposal, changes, &problems, &lookup(&integration))
    }

    /// Each invalid declaration's kind name and entry line.
    fn kinds(invalid: &[Invalid]) -> Vec<(&'static str, Option<usize>)> {
        invalid
            .iter()
            .map(|found| {
                (
                    found.kind.name(),
                    found.entry.as_ref().map(|entry| entry.line),
                )
            })
            .collect()
    }

    /// The `Declarations` of `only` and `modified` paths.
    fn declared(only: &[&str], modified: &[&str]) -> Declarations {
        let bytes = |paths: &[&str]| paths.iter().map(|path| path.as_bytes().to_vec()).collect();
        Declarations {
            only: bytes(only),
            modified: bytes(modified),
        }
    }

    /// D-08: `only a/b` beside `only a` is redundant, naming `only a`; a
    /// sibling sharing a byte prefix (`only ab`) is not nested; a repeat is
    /// redundant; and `modified a/x` under `only a` is an overlap, while
    /// `only a` hides the shared `a/x`.
    #[test]
    fn nested_and_duplicate_declarations_are_redundant() {
        use ChangeKind::{Added, Modified};
        let nested = build(&declared(&["a/b", "a"], &[])).expect("the paths normalize");
        let invalid = judged(
            &nested,
            &[change(Added, b"a/x"), change(Added, b"a/b/y")],
            &[],
        );
        assert_eq!(kinds(&invalid), [("redundant", Some(2))], "{invalid:#?}");
        assert!(invalid[0].detail.contains("line 1: only a"), "{invalid:#?}");

        let siblings = build(&declared(&["a", "ab"], &[])).expect("the paths normalize");
        let invalid = judged(
            &siblings,
            &[change(Added, b"a/x"), change(Added, b"ab/y")],
            &[],
        );
        assert_eq!(kinds(&invalid), [], "{invalid:#?}");

        let repeated = build(&declared(&["a", "a"], &[])).expect("the paths normalize");
        let invalid = judged(&repeated, &[change(Added, b"a/x")], &[]);
        assert_eq!(kinds(&invalid), [("redundant", Some(2))], "{invalid:#?}");
        assert!(invalid[0].detail.contains("line 1: only a"), "{invalid:#?}");

        let overlapping = build(&declared(&["a"], &["a/x"])).expect("the paths normalize");
        let invalid = judged(&overlapping, &[change(Modified, b"a/x")], &[]);
        assert_eq!(
            kinds(&invalid),
            [("hides_shared_path", Some(1)), ("overlap", Some(2))],
            "{invalid:#?}"
        );
        assert!(invalid[1].detail.contains("line 1: only a"), "{invalid:#?}");
    }

    /// `(kind, path)` of each of `entries`, for comparison.
    fn keyed(entries: &[Entry]) -> Vec<(&'static str, &[u8])> {
        entries
            .iter()
            .map(|entry| (entry.kind.keyword(), entry.path.as_slice()))
            .collect()
    }

    /// D-29, INIT-02: the tip's manifest and a proposal compare as entry
    /// sets. Equal sets in another order, with a comment and a trailing `/`
    /// on the tip's side, give `None`; one extra `only` entry on either side
    /// lands on that side alone; `only a` against `modified a` gives one
    /// entry on each side; each side is sorted by path bytes, then kind; two
    /// empty sides give `None`, and an empty proposal against entries is a
    /// difference.
    #[test]
    fn difference_compares_entry_sets() {
        let tip = parse(b"# mine\nonly b/\nonly a\n").expect("the manifest parses");
        let proposal = build(&declared(&["a", "b"], &[])).expect("the paths normalize");
        assert_eq!(difference(&tip.entries, &proposal.entries), None);

        let fewer = build(&declared(&["a"], &[])).expect("the path normalizes");
        let found = difference(&tip.entries, &fewer.entries).expect("b differs");
        assert_eq!(keyed(&found.tip_only), [("only", &b"b"[..])]);
        assert_eq!(keyed(&found.proposal_only), []);
        assert_eq!(found.paths(), [b"b".to_vec()]);

        let more = build(&declared(&["a", "b", "c"], &[])).expect("the paths normalize");
        let found = difference(&tip.entries, &more.entries).expect("c differs");
        assert_eq!(keyed(&found.tip_only), []);
        assert_eq!(keyed(&found.proposal_only), [("only", &b"c"[..])]);

        let only = proposal_of(&[(EntryKind::Only, "a")]);
        let modified = proposal_of(&[(EntryKind::Modified, "a")]);
        let found = difference(&only.entries, &modified.entries).expect("the kinds differ");
        assert_eq!(keyed(&found.tip_only), [("only", &b"a"[..])]);
        assert_eq!(keyed(&found.proposal_only), [("modified", &b"a"[..])]);
        assert_eq!(found.paths(), [b"a".to_vec()]);

        let unsorted = proposal_of(&[
            (EntryKind::Only, "z"),
            (EntryKind::Modified, "m"),
            (EntryKind::Only, "b"),
            (EntryKind::Only, "m"),
        ]);
        let found = difference(&unsorted.entries, &[]).expect("every entry differs");
        assert_eq!(
            keyed(&found.tip_only),
            [
                ("only", &b"b"[..]),
                ("only", b"m"),
                ("modified", b"m"),
                ("only", b"z")
            ]
        );
        assert_eq!(found.paths(), [b"b".to_vec(), b"m".to_vec(), b"z".to_vec()]);

        assert_eq!(difference(&[], &[]), None);
    }

    /// D-08: an `only` entry covering no path the branches differ at.
    #[test]
    fn declaration_covering_nothing_is_invalid() {
        let proposal = build(&declared(&["z"], &[])).expect("the path normalizes");
        let invalid = judged(
            &proposal,
            &[change(ChangeKind::Added, b"a.txt")],
            &[b"README"],
        );
        assert_eq!(
            kinds(&invalid),
            [("covers_nothing", Some(1))],
            "{invalid:#?}"
        );
    }

    /// INIT-02: init never proposes a `shared` entry, even one that would
    /// classify an added path.
    #[test]
    fn shared_entry_is_refused() {
        let proposal = proposal_of(&[(EntryKind::Shared, "x")]);
        let invalid = judged(&proposal, &[change(ChangeKind::Added, b"x")], &[]);
        assert_eq!(kinds(&invalid), [("shared_entry", Some(1))], "{invalid:#?}");
    }

    /// The manifest limit: a 65,536-byte proposal is accepted and a
    /// 65,537-byte one is `too_large`, for the proposal as a whole.
    #[test]
    fn oversized_proposal_is_invalid() {
        for (size, expected) in [(65_536, vec![]), (65_537, vec![("too_large", None)])] {
            let path = vec![b'a'; size - b"only \n".len()];
            let proposal = build(&Declarations {
                only: vec![path.clone()],
                modified: Vec::new(),
            })
            .expect("the path normalizes");
            assert_eq!(proposal.bytes.len(), size);
            let invalid = judged(&proposal, &[change(ChangeKind::Added, &path)], &[]);
            assert_eq!(kinds(&invalid), expected, "{size} bytes: {invalid:#?}");
            if let Some(found) = invalid.first() {
                assert!(
                    found.detail.contains("65537 bytes") && found.detail.contains("64 KiB"),
                    "{found:#?}"
                );
            }
        }
    }

    /// D-11: every invalid declaration of one proposal, each once under the
    /// first kind of the precedence, in proposal order.
    #[test]
    fn invalid_declarations_are_all_reported() {
        use ChangeKind::{Added, Modified};
        use EntryKind::{Only, Shared};
        let proposal = proposal_of(&[
            (Shared, "s"),
            (Only, "lib"),
            (EntryKind::Modified, "docs"),
            (EntryKind::Modified, "m"),
            (Only, "n"),
            (Only, "n/x"),
            (Only, ".wsx.conf"),
            (Only, "m/sub"),
        ]);
        let changes = [
            change(Modified, b"docs/a.md"),
            change(Modified, b"m"),
            change(Added, b"n/x/f"),
        ];
        let invalid = judged(&proposal, &changes, &[b"lib/x.rs"]);
        assert_eq!(
            kinds(&invalid),
            [
                ("shared_entry", Some(1)),
                ("hides_shared_path", Some(2)),
                ("not_a_changed_path", Some(3)),
                ("overlap", Some(4)),
                ("redundant", Some(6)),
                ("redundant_builtin", Some(7)),
                ("covers_nothing", Some(8)),
            ],
            "{invalid:#?}"
        );
    }

    /// The case count the property runs, at least, as in `manifest`.
    const PROPERTY_CASES: u32 = 2048;

    /// `manifest`'s property config: `PROPERTY_CASES` cases and no failure
    /// file, since the container mounts the checkout read-only.
    fn property_config() -> Config {
        Config {
            cases: PROPERTY_CASES,
            failure_persistence: None,
            ..Config::default()
        }
    }

    /// `manifest`'s git tree name: 1 to 11 bytes from 1 to 255 except `/`,
    /// never `.` or `..`, weighted toward printable bytes and spaces.
    fn component() -> impl Strategy<Value = Vec<u8>> {
        proptest::collection::vec(
            prop_oneof![2 => 1u8..=255u8, 2 => 0x21u8..=0x7eu8, 1 => Just(b' ')],
            1..12,
        )
        .prop_filter("a git tree name", |name| {
            !name.contains(&b'/') && name != b"." && name != b".."
        })
    }

    /// `manifest`'s git path: 1 to 3 components joined with `/`.
    fn git_path() -> impl Strategy<Value = Vec<u8>> {
        proptest::collection::vec(component(), 1..4).prop_map(|parts| parts.join(&b'/'))
    }

    /// Declarations in argv order, each `only` (true) or `modified`.
    type Declared = Vec<(bool, Vec<u8>)>;

    /// Up to five declarations, each `only` (true) or `modified`, in argv
    /// order, with the same declarations in a shuffled order.
    fn declarations() -> impl Strategy<Value = (Declared, Declared)> {
        proptest::collection::vec((any::<bool>(), git_path()), 0..6)
            .prop_flat_map(|declared| (Just(declared.clone()), Just(declared).prop_shuffle()))
    }

    /// The `Declarations` `declared` gives, each list in its order.
    fn split(declared: &[(bool, Vec<u8>)]) -> Declarations {
        let pick = |only: bool| {
            declared
                .iter()
                .filter(|(kind, _)| *kind == only)
                .map(|(_, path)| path.clone())
                .collect()
        };
        Declarations {
            only: pick(true),
            modified: pick(false),
        }
    }

    /// D-25: a `modified` entry must equal the path of a modified, retyped
    /// or deleted change; a directory of one, or an added path, is not one.
    #[test]
    fn modified_must_equal_a_changed_path() {
        use ChangeKind::{Added, Deleted, Modified, TypeChanged};
        let proposal = build(&declared(&[], &["src", "new.txt", "link", "gone.txt"]))
            .expect("the paths normalize");
        let changes = [
            change(Modified, b"src/a.txt"),
            change(Added, b"new.txt"),
            change(TypeChanged, b"link"),
            change(Deleted, b"gone.txt"),
        ];
        let invalid = judged(&proposal, &changes, &[]);
        // `build` sorts the entries: gone.txt, link, new.txt, src.
        assert_eq!(
            kinds(&invalid),
            [
                ("not_a_changed_path", Some(3)),
                ("not_a_changed_path", Some(4))
            ],
            "{invalid:#?}"
        );
        let paths: Vec<&[u8]> = invalid
            .iter()
            .filter_map(|found| found.entry.as_ref().map(|entry| entry.path.as_slice()))
            .collect();
        assert_eq!(paths, [&b"new.txt"[..], b"src"]);
    }

    /// D-07: an `only` entry covering integration paths, under which the
    /// workspace adds nothing, is reported once as `hides_shared_path` with
    /// the first 20 hidden paths in byte order and their total, not as
    /// `covers_nothing`, which ranks below it.
    #[test]
    fn only_hiding_a_shared_path_is_refused() {
        let shared: Vec<Vec<u8>> = (0..25)
            .map(|n| format!("src/f{n:02}").into_bytes())
            .collect();
        let unchanged: Vec<&[u8]> = shared.iter().map(Vec::as_slice).collect();
        let proposal = build(&declared(&["src"], &[])).expect("the path normalizes");
        let invalid = judged(
            &proposal,
            &[change(ChangeKind::Added, b"notes.txt")],
            &unchanged,
        );
        assert_eq!(
            kinds(&invalid),
            [("hides_shared_path", Some(1))],
            "{invalid:#?}"
        );
        assert_eq!(invalid[0].hidden, shared[..20].to_vec());
        assert_eq!(invalid[0].hidden_total, 25);
        assert!(
            invalid[0].detail.contains("would hide 25 shared paths"),
            "{invalid:#?}"
        );
    }

    /// D-10, D-11, D-21: an edited manifest is judged line by line. Every
    /// line that parses alone is an entry in file order, with its line
    /// number, a `-`-leading path included; a `shared` line is
    /// `shared_entry`; each line that does not parse is `unparsable` with
    /// its number and the parse message, none skipped; comments yield
    /// nothing; and the proposal is the file's bytes. Control: a file whose
    /// lines all parse reads back as its entries with nothing invalid.
    #[test]
    fn manifest_file_lines_are_judged_one_by_one() {
        let file = b"only a\nshared b\nonly c\r\nbogus d\n# a comment\nonly -dash\n";
        let proposal = from_manifest(file);
        assert_eq!(proposal.bytes, file);
        let entries: Vec<(&str, &[u8], usize)> = proposal
            .entries
            .iter()
            .map(|entry| (entry.kind.keyword(), entry.path.as_slice(), entry.line))
            .collect();
        assert_eq!(
            entries,
            [
                ("only", &b"a"[..], 1),
                ("shared", b"b", 2),
                ("only", b"-dash", 6)
            ]
        );
        assert!(proposal.parsed.is_err(), "{proposal:?}");
        let changes = [
            change(ChangeKind::Added, b"-dash"),
            change(ChangeKind::Added, b"a"),
            change(ChangeKind::Added, b"b"),
        ];
        let invalid = judged(&proposal, &changes, &[]);
        assert_eq!(
            kinds(&invalid),
            [
                ("shared_entry", Some(2)),
                ("unparsable", None),
                ("unparsable", None)
            ],
            "{invalid:#?}"
        );
        assert!(
            invalid[1].detail.starts_with("line 3: ")
                && invalid[1].detail.contains("carriage return"),
            "{invalid:#?}"
        );
        assert!(
            invalid[2].detail.starts_with("line 4: ")
                && invalid[2].detail.contains("expected a comment"),
            "{invalid:#?}"
        );

        let file = b"only a\n# a comment\n\nonly -dash\n";
        let proposal = from_manifest(file);
        assert_eq!(proposal.bytes, file);
        let parsed = proposal.parsed.as_ref().expect("every line parses");
        assert_eq!(parsed.entries, proposal.entries);
        assert_eq!(proposal.entries.len(), 2, "{proposal:?}");
        assert_eq!(kinds(&judged(&proposal, &changes[..2], &[])), []);
    }

    /// No declarations give an empty proposal with nothing invalid; an empty
    /// `--only` or `--modified` value is a usage problem naming its flag.
    #[test]
    fn empty_declarations_give_an_empty_proposal() {
        let proposal = build(&Declarations::default()).expect("nothing to normalize");
        assert!(proposal.bytes.is_empty(), "{proposal:?}");
        assert!(proposal.entries.is_empty(), "{proposal:?}");
        let invalid = judged(&proposal, &[], &[b"README"]);
        assert_eq!(kinds(&invalid), [], "{invalid:#?}");
        for (declarations, flag) in [
            (declared(&[""], &[]), "--only"),
            (declared(&[], &[""]), "--modified"),
        ] {
            let Err(UsageProblem(message)) = build(&declarations) else {
                panic!("an empty {flag} value was accepted");
            };
            assert!(
                message.starts_with(&format!("{flag} ")) && message.contains("empty"),
                "{message}"
            );
        }
    }

    /// One generated file of the two trees: its components, as indices into
    /// a pool of names so that paths share directories; its role (0 only on
    /// the integration branch and unchanged, 1 added, 2 modified, 3
    /// retyped, 4 deleted); whether a classifying declaration is dropped
    /// (0 of 0..8); and which of its directories an `only` declaration
    /// names.
    type File = (Vec<Index>, u8, u8, Index);

    /// One extra declaration: `only` (true) or `modified`; its source (0 a
    /// file, 1 a directory of a file, 2 `fresh`); which file and which of
    /// its directories; and a fresh path.
    type Extra = (bool, u8, Index, Index, Vec<u8>);

    /// A pool of 1 to 4 names, up to 8 files and up to 3 extra declarations.
    fn trees_and_declarations() -> impl Strategy<Value = (Vec<Vec<u8>>, Vec<File>, Vec<Extra>)> {
        (
            proptest::collection::vec(component(), 1..5),
            proptest::collection::vec(
                (
                    proptest::collection::vec(any::<Index>(), 1..4),
                    0u8..5,
                    0u8..8,
                    any::<Index>(),
                ),
                1..9,
            ),
            proptest::collection::vec(
                (
                    any::<bool>(),
                    0u8..3,
                    any::<Index>(),
                    any::<Index>(),
                    git_path(),
                ),
                0..4,
            ),
        )
    }

    /// `path` and each directory above it, shortest first.
    fn prefixes(path: &[u8]) -> Vec<Vec<u8>> {
        let mut found: Vec<Vec<u8>> = path
            .iter()
            .enumerate()
            .filter(|(_, byte)| **byte == b'/')
            .map(|(at, _)| path[..at].to_vec())
            .collect();
        found.push(path.to_vec());
        found
    }

    /// D-05: for generated trees and declarations, every proposal init
    /// accepts (nothing invalid, every difference classified) is one
    /// `check::evaluate` finds no problem in. At least one case in ten is
    /// accepted, so the property is not vacuous.
    #[test]
    fn accepted_proposal_passes_check_evaluate() {
        let ran = AtomicU32::new(0);
        let accepted = AtomicU32::new(0);
        proptest!(property_config(), |((pool, files, extras) in trees_and_declarations())| {
            ran.fetch_add(1, Ordering::Relaxed);
            // The files' paths, first role kept, then only those no other
            // file lies under, so the two trees are trees.
            let mut placed: Vec<(Vec<u8>, u8, u8, Index)> = Vec::new();
            for (parts, role, drop, depth) in files {
                let path = parts
                    .iter()
                    .map(|part| pool[part.index(pool.len())].clone())
                    .collect::<Vec<_>>()
                    .join(&b'/');
                if placed.iter().all(|(other, ..)| *other != path) {
                    placed.push((path, role, drop, depth));
                }
            }
            let all: Vec<Vec<u8>> = placed.iter().map(|(path, ..)| path.clone()).collect();
            placed.retain(|(path, ..)| {
                !all.iter().any(|other| other != path && covers(path, other))
            });
            let integration: BTreeSet<Vec<u8>> = placed
                .iter()
                .filter(|(_, role, ..)| *role != 1)
                .map(|(path, ..)| path.clone())
                .collect();
            let mut changes: Vec<TreeChange> = placed
                .iter()
                .filter_map(|(path, role, ..)| {
                    let kind = match role {
                        1 => ChangeKind::Added,
                        2 => ChangeKind::Modified,
                        3 => ChangeKind::TypeChanged,
                        4 => ChangeKind::Deleted,
                        _ => return None,
                    };
                    Some(change(kind, path))
                })
                .collect();
            changes.sort_by(|a, b| a.path.cmp(&b.path));
            let mut declarations = Declarations::default();
            for (path, role, drop, depth) in &placed {
                match (role, drop) {
                    (0, _) | (_, 0) => {}
                    (1, _) => {
                        let above = prefixes(path);
                        declarations.only.push(above[depth.index(above.len())].clone());
                    }
                    _ => declarations.modified.push(path.clone()),
                }
            }
            for (only, source, file, depth, fresh) in extras {
                let path = match source {
                    0 | 1 if !all.is_empty() => {
                        let chosen = &all[file.index(all.len())];
                        if source == 0 {
                            chosen.clone()
                        } else {
                            let above = prefixes(chosen);
                            above[depth.index(above.len())].clone()
                        }
                    }
                    _ => fresh,
                };
                if only {
                    declarations.only.push(path);
                } else {
                    declarations.modified.push(path);
                }
            }
            let proposal = build(&declarations).expect("a git path normalizes");
            let model = candidate(&proposal);
            let carried = carried(&model, &integration);
            let problems = check::evaluate(&model, &changes, &carried);
            let invalid = judge(&proposal, &changes, &problems, &lookup(&integration));
            let unclassified = changes
                .iter()
                .any(|change| classify(&model, change).classification == Classification::Unclassified);
            // A case init does not accept returns here, not through
            // prop_assume!, so proptest's local-reject limit never ends the run.
            if !invalid.is_empty() || unclassified {
                return Ok(());
            }
            accepted.fetch_add(1, Ordering::Relaxed);
            prop_assert!(
                check::evaluate(&model, &changes, &carried).is_empty(),
                "init accepted {:?} over {:?} with integration {:?}, and check found {:?}",
                String::from_utf8_lossy(&proposal.bytes),
                changes,
                integration,
                problems
            );
        });
        let (ran, accepted) = (
            ran.load(Ordering::Relaxed),
            accepted.load(Ordering::Relaxed),
        );
        eprintln!("accepted {accepted} of {ran} cases");
        assert!(
            accepted.saturating_mul(10) >= ran,
            "only {accepted} of {ran} generated proposals were accepted, below one in ten"
        );
    }

    proptest! {
        #![proptest_config(property_config())]

        /// D-06: the proposal's bytes do not depend on the flags' order, and
        /// they parse back to exactly the entries, `only` entries first and
        /// then `modified` ones, each sorted by path bytes; a path declared
        /// both `only` and `modified` is refused as an overlap instead.
        #[test]
        fn proposal_round_trips((declared, shuffled) in declarations()) {
            let proposal = build(&split(&declared)).expect("a git path normalizes");
            let reordered = build(&split(&shuffled)).expect("a git path normalizes");
            prop_assert_eq!(&proposal.bytes, &reordered.bytes);
            let mut expected: Vec<(EntryKind, Vec<u8>)> = Vec::new();
            for only in [true, false] {
                let mut paths: Vec<Vec<u8>> = declared
                    .iter()
                    .filter(|(kind, _)| *kind == only)
                    .map(|(_, path)| path.clone())
                    .collect();
                paths.sort();
                let kind = if only { EntryKind::Only } else { EntryKind::Modified };
                expected.extend(paths.into_iter().map(|path| (kind.clone(), path)));
            }
            // A path both `only` and `modified` is a manifest parse refuses
            // (Problem::Overlap); `judge` reports it as an overlap entry.
            let overlaps = declared.iter().any(|(only, a)| {
                *only
                    && declared
                        .iter()
                        .any(|(other, b)| !*other && (covers(a, b) || covers(b, a)))
            });
            if overlaps {
                let refused = parse(&proposal.bytes).expect_err("an overlap is refused");
                prop_assert!(
                    matches!(refused.problem, Problem::Overlap { .. }),
                    "{:?}",
                    refused
                );
                return Ok(());
            }
            let parsed = parse(&proposal.bytes).expect("the proposal parses");
            let got: Vec<(EntryKind, Vec<u8>)> = parsed
                .entries
                .iter()
                .map(|entry| (entry.kind.clone(), entry.path.clone()))
                .collect();
            prop_assert_eq!(got, expected);
            prop_assert_eq!(&parsed.entries, &proposal.entries);
        }
    }
}
