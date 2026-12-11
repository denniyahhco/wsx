//! The version 1 cut record, stored as a git blob.

use std::fmt::Write as _;

use crate::git::{ObjectId, c_quote};
use crate::model::CUT_RECORD_PREFIX;

use super::Replayed;

/// The full ref name that records the PR branch.
pub(crate) fn record_ref(branch: &[u8]) -> Vec<u8> {
    [CUT_RECORD_PREFIX, branch].concat()
}

/// A record for the commits a successful cut replayed.
pub(crate) fn encode(
    source: &[u8],
    source_tip: &ObjectId,
    pr_tip: &ObjectId,
    base: &ObjectId,
    replayed: &[Replayed],
) -> Vec<u8> {
    let mut text = format!(
        "wsx-cut 1\nsource {}\nsource-tip {source_tip}\npr-tip {pr_tip}\nbase {base}\n",
        String::from_utf8_lossy(&c_quote(source))
    );
    for pick in replayed {
        writeln!(text, "pick {} {}", pick.source, pick.commit).expect("writing to a String");
    }
    text.into_bytes()
}
