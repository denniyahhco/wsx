//! The presets of `wsx init` (D-09, D-30): opt-in lists of well-known
//! personal top-level names, each proposed as an `only` entry.
//!
//! A preset matches path names only. It takes the first component of each
//! path the workspace branch adds, from the tree diff, keeps the names a
//! chosen preset lists, and asks the integration tip once, through one
//! NUL-framed lookup, which of them it holds; those are dropped (D-07). It
//! never reads a file's contents (IF-02) and never proposes a `modified` or
//! `shared` entry. `.gsd*` becomes one literal entry per matching name,
//! because the manifest has no globs.
//!
//! The agents preset lists `.claude` and `.codex` as names only (D-30,
//! reversing D-22): the preset reads names from the tree diff and never the
//! contents of any path. Those two literals in `AGENTS` are the one
//! allowance of IF-02's source scan.

use crate::git::{self, ChangeKind, TreeChange};

/// One preset `--preset` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Preset {
    /// `agents`: agent directories and root agent instruction files.
    Agents,
    /// `gsd`: `.planning` and each top-level name starting with `.gsd`.
    Gsd,
}

/// Every preset, in the order usage and errors list them.
pub(crate) const PRESETS: [Preset; 2] = [Preset::Agents, Preset::Gsd];

impl Preset {
    /// The preset's name as `--preset` takes it.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Preset::Agents => "agents",
            Preset::Gsd => "gsd",
        }
    }

    /// The preset `name` names, or `None`.
    pub(crate) fn parse(name: &str) -> Option<Preset> {
        PRESETS.into_iter().find(|preset| preset.name() == name)
    }

    /// Whether the top-level name `name` is one this preset proposes.
    fn matches(self, name: &[u8]) -> bool {
        match self {
            Preset::Agents => AGENTS.contains(&name),
            Preset::Gsd => name == GSD_PLANNING || name.starts_with(GSD_PREFIX),
        }
    }
}

/// The agents preset's names, exactly the list docs/init.md publishes.
pub(crate) const AGENTS: [&[u8]; 14] = [
    b".agents",
    b".bg-shell",
    b".claude",
    b".codex",
    b".cursor",
    b".gemini",
    b".mcp.json",
    b".omx",
    b".opencode",
    b"AGENTS.md",
    b"CLAUDE.local.md",
    b"CLAUDE.md",
    b"GEMINI.md",
    b"skills-lock.json",
];

/// The GSD planning directory, a name of the gsd preset.
const GSD_PLANNING: &[u8] = b".planning";

/// The prefix of the gsd preset's other names.
const GSD_PREFIX: &[u8] = b".gsd";

/// Whether the integration tip holds each of the names it is given, one
/// answer per name in order.
pub(crate) type IntegrationHas<'a> = dyn Fn(&[&[u8]]) -> Result<Vec<bool>, git::Error> + 'a;

/// The `only` paths `presets` propose for `changes`, the diff from the
/// integration tip to the workspace tip: the first component of every added
/// path that a chosen preset lists and `integration_has` reports absent,
/// sorted by bytes and deduplicated. `integration_has` is asked once, for
/// every candidate together, and not at all when there is none; an answer
/// short of one per name proposes fewer names, never a present one.
pub(crate) fn expand(
    presets: &[Preset],
    changes: &[TreeChange],
    integration_has: &IntegrationHas<'_>,
) -> Result<Vec<Vec<u8>>, git::Error> {
    let mut names: Vec<&[u8]> = changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Added)
        .filter_map(|change| change.path.split(|byte| *byte == b'/').next())
        .filter(|name| presets.iter().any(|preset| preset.matches(name)))
        .collect();
    names.sort_unstable();
    names.dedup();
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let present = integration_has(&names)?;
    Ok(names
        .into_iter()
        .zip(present)
        .filter(|(_, present)| !present)
        .map(|(name, _)| name.to_vec())
        .collect())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::{Preset, expand};
    use crate::git::{self, ChangeKind, TreeChange};

    /// The change of `kind` at `path`.
    fn change(kind: ChangeKind, path: &str) -> TreeChange {
        TreeChange {
            kind,
            path: path.as_bytes().to_vec(),
        }
    }

    /// What `expand` gives for `presets` over `changes`, with an
    /// integration tip holding exactly `present`, and every name list the
    /// lookup was asked about.
    fn expanded(
        presets: &[Preset],
        changes: &[TreeChange],
        present: &[&str],
    ) -> (Vec<String>, Vec<Vec<String>>) {
        let asked = RefCell::new(Vec::new());
        let lookup = |names: &[&[u8]]| -> Result<Vec<bool>, git::Error> {
            let names: Vec<String> = names
                .iter()
                .map(|name| String::from_utf8_lossy(name).into_owned())
                .collect();
            let answers = names
                .iter()
                .map(|name| present.contains(&name.as_str()))
                .collect();
            asked.borrow_mut().push(names);
            Ok(answers)
        };
        let names = expand(presets, changes, &lookup)
            .expect("the lookup does not fail")
            .into_iter()
            .map(|name| String::from_utf8(name).expect("a UTF-8 name"))
            .collect();
        (names, asked.into_inner())
    }

    /// D-09, D-07: each preset proposes the top-level names it lists that
    /// the workspace adds under, sorted by bytes, except one the
    /// integration tip holds; `.gsd*` gives one name per match; the
    /// lookup is asked once per expansion.
    #[test]
    fn presets_skip_names_on_integration() {
        let changes: Vec<TreeChange> = [
            ".cursor/rules.md",
            ".gsd-backup/x",
            ".gsd/state.json",
            ".planning/notes.md",
            "AGENTS.md",
            "CLAUDE.md",
        ]
        .into_iter()
        .map(|path| change(ChangeKind::Added, path))
        .collect();
        let (agents, asked) = expanded(&[Preset::Agents], &changes, &["CLAUDE.md"]);
        assert_eq!(agents, [".cursor", "AGENTS.md"]);
        assert_eq!(asked, [[".cursor", "AGENTS.md", "CLAUDE.md"]]);
        let (gsd, asked) = expanded(&[Preset::Gsd], &changes, &["CLAUDE.md"]);
        assert_eq!(gsd, [".gsd", ".gsd-backup", ".planning"]);
        assert_eq!(asked.len(), 1, "{asked:?}");
        let (both, asked) = expanded(&[Preset::Gsd, Preset::Agents], &changes, &["CLAUDE.md"]);
        assert_eq!(
            both,
            [".cursor", ".gsd", ".gsd-backup", ".planning", "AGENTS.md"]
        );
        assert_eq!(asked.len(), 1, "{asked:?}");
    }

    /// D-09, D-30: the agents list is in byte order with no repeat, the
    /// order docs/init.md publishes it in.
    #[test]
    fn agents_list_is_in_byte_order() {
        assert!(
            super::AGENTS.windows(2).all(|pair| pair[0] < pair[1]),
            "{:?}",
            super::AGENTS
        );
    }

    /// D-09: a preset name nested below the top level, or a top-level name
    /// the workspace modifies or deletes rather than adds, gives no entry,
    /// and the integration tip is not asked.
    #[test]
    fn presets_match_top_level_names_only() {
        let all = [Preset::Agents, Preset::Gsd];
        for changes in [
            vec![
                change(ChangeKind::Added, "docs/AGENTS.md"),
                change(ChangeKind::Added, "sub/.gsd/x"),
                change(ChangeKind::Modified, "AGENTS.md"),
            ],
            vec![
                change(ChangeKind::Deleted, "AGENTS.md"),
                change(ChangeKind::TypeChanged, ".planning"),
            ],
        ] {
            let (names, asked) = expanded(&all, &changes, &[]);
            assert_eq!(names, Vec::<String>::new(), "{changes:?}");
            assert_eq!(asked, Vec::<Vec<String>>::new(), "{changes:?}");
        }
    }
}
