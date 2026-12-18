//! The manifest `wsx init` proposes from its `--only` and `--modified`
//! declarations, and the declarations it cannot accept (D-06, D-07, D-25).
//!
//! `build` turns the declarations into manifest lines in a fixed order and
//! parses the bytes back; `judge` names every declaration that is wrong
//! for the branches, from the problems `check::evaluate` finds in the
//! candidate model and the tree diff, so init judges by check's rules.

use crate::check::{Problem, ProblemKind};
use crate::cli::commands::{MODIFIED_FLAG, ONLY_FLAG};
use crate::git::{ChangeKind, TreeChange, c_quote};
use crate::model::manifest::{self, Entry, EntryKind, Manifest, ParseError, encode_path};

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
}

/// Why a declaration cannot be accepted.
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
}

impl InvalidKind {
    /// The kind's name as the JSON output writes it.
    pub fn name(self) -> &'static str {
        match self {
            InvalidKind::HidesSharedPath => "hides_shared_path",
            InvalidKind::NotAChangedPath => "not_a_changed_path",
            InvalidKind::RedundantBuiltin => "redundant_builtin",
            InvalidKind::RoundTrip => "round_trip",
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
    })
}

/// Every declaration of `proposal` init cannot accept, in proposal order
/// after any round-trip failure: `changes` is the diff from the integration
/// tip to the workspace tip, `problems` what `check::evaluate` found in
/// the candidate model, and `hidden` lists the integration tree's paths an
/// entry path covers (the first ones and the total). An entry a built-in
/// covers is redundant and judged no further, as check judges it.
pub(crate) fn judge(
    proposal: &Proposal,
    changes: &[TreeChange],
    problems: &[Problem],
    hidden: &Hidden<'_>,
) -> Vec<Invalid> {
    let mut invalid = Vec::new();
    let whole = |detail: String| Invalid {
        kind: InvalidKind::RoundTrip,
        entry: None,
        detail,
        hidden: Vec::new(),
        hidden_total: 0,
    };
    match &proposal.parsed {
        Err(err) => invalid.push(whole(format!(
            "the proposed manifest does not parse: {err}"
        ))),
        Ok(parsed) if parsed.entries != proposal.entries => invalid.push(whole(
            "the proposed manifest does not read back as the declared paths".to_owned(),
        )),
        Ok(_) => {}
    }
    let problem = |kind: ProblemKind, path: &[u8]| {
        problems
            .iter()
            .find(|problem| problem.kind == kind && problem.path == path)
    };
    for entry in &proposal.entries {
        let line = String::from_utf8_lossy(&entry.text).into_owned();
        let one = |kind: InvalidKind, detail: String| Invalid {
            kind,
            entry: Some(entry.clone()),
            detail,
            hidden: Vec::new(),
            hidden_total: 0,
        };
        if let Some(redundant) = problem(ProblemKind::RedundantBuiltin, &entry.path) {
            invalid.push(one(
                InvalidKind::RedundantBuiltin,
                redundant.detail.clone().unwrap_or_default(),
            ));
            continue;
        }
        match entry.kind {
            EntryKind::Only if problem(ProblemKind::StaleOnly, &entry.path).is_some() => {
                let (paths, total) = hidden(&entry.path);
                let mut found = one(
                    InvalidKind::HidesSharedPath,
                    format!(
                        "{line} would hide {total} shared {} the integration branch carries",
                        if total == 1 { "path" } else { "paths" }
                    ),
                );
                found.hidden = paths;
                found.hidden_total = total;
                invalid.push(found);
            }
            EntryKind::Modified
                if !changes.iter().any(|change| {
                    change.path == entry.path
                        && matches!(
                            change.kind,
                            ChangeKind::Modified | ChangeKind::TypeChanged | ChangeKind::Deleted
                        )
                }) =>
            {
                invalid.push(one(
                    InvalidKind::NotAChangedPath,
                    format!(
                        "{line} names no path the workspace branch changes or deletes; \
                         declare the changed file itself"
                    ),
                ));
            }
            _ => {}
        }
    }
    invalid
}
