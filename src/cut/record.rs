//! The version 1 cut record, stored as a git blob.

use std::fmt::Write as _;

use crate::git::{ObjectId, c_quote};
use crate::model::CUT_RECORD_PREFIX;

use super::Replayed;

/// The disposition of a selected source commit, in range order.
pub(super) enum Entry {
    Pick(Replayed),
    Drop(ObjectId),
    Applied(ObjectId),
}

impl Entry {
    pub(super) fn skipped(&self) -> Option<(&ObjectId, &'static str)> {
        match self {
            Self::Pick(_) => None,
            Self::Drop(id) => Some((id, "dropped")),
            Self::Applied(id) => Some((id, "already applied")),
        }
    }
}

/// The full ref name that records the PR branch.
pub(crate) fn record_ref(branch: &[u8]) -> Vec<u8> {
    [CUT_RECORD_PREFIX, branch].concat()
}

/// A record for the commits a successful cut replayed.
pub(super) fn encode(
    source: &[u8],
    source_tip: &ObjectId,
    pr_tip: &ObjectId,
    base: &ObjectId,
    scope: Option<&[u8]>,
    entries: &[Entry],
) -> Vec<u8> {
    let mut text = format!(
        "wsx-cut 1\nsource {}\nsource-tip {source_tip}\npr-tip {pr_tip}\nbase {base}\n",
        String::from_utf8_lossy(&c_quote(source))
    );
    if let Some(scope) = scope {
        writeln!(text, "scope {}", String::from_utf8_lossy(&c_quote(scope)))
            .expect("writing to a String");
    }
    for entry in entries {
        match entry {
            Entry::Pick(pick) => writeln!(text, "pick {} {}", pick.source, pick.commit),
            Entry::Drop(id) => writeln!(text, "drop {id}"),
            Entry::Applied(id) => writeln!(text, "applied {id}"),
        }
        .expect("writing to a String");
    }
    text.into_bytes()
}
