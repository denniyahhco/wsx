//! The version 1 cut record, stored as a git blob.

use std::fmt::Write as _;

use crate::git::{ObjectId, c_quote, c_unquote};
use crate::model::CUT_RECORD_PREFIX;

use super::Replayed;

/// The disposition of a source commit: each selected commit in range order,
/// then each left-out commit proven landed on the base (D-05).
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Entry {
    Pick(Replayed),
    Drop(ObjectId),
    Applied(ObjectId),
    /// A commit the scoped cut left out whose non-personal change a trial
    /// replay proves is already on the fetched base.
    Landed(ObjectId),
}

impl Entry {
    /// The source commit, whatever became of it.
    pub(super) fn source(&self) -> &ObjectId {
        match self {
            Self::Pick(pick) => &pick.source,
            Self::Drop(id) | Self::Applied(id) | Self::Landed(id) => id,
        }
    }

    pub(super) fn skipped(&self) -> Option<(&ObjectId, &'static str)> {
        match self {
            Self::Pick(_) => None,
            Self::Drop(id) => Some((id, "dropped")),
            Self::Applied(id) => Some((id, "already applied")),
            Self::Landed(id) => Some((id, "landed")),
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
            Entry::Landed(id) => writeln!(text, "landed {id}"),
        }
        .expect("writing to a String");
    }
    text.into_bytes()
}

/// The version 1 record read from the blob.
#[derive(Debug, PartialEq, Eq)]
pub struct Record {
    pub(super) source: Vec<u8>,
    pub(super) source_tip: ObjectId,
    pub(super) pr_tip: ObjectId,
    pub(super) base: ObjectId,
    pub(super) scope: Option<Vec<u8>>,
    pub(super) entries: Vec<Entry>,
}

/// A record format the reader cannot interpret.
#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    UnknownVersion(Vec<u8>),
    Malformed(usize),
}

/// Read a version 1 record. A malformed line is numbered from 1.
pub fn parse(bytes: &[u8]) -> Result<Record, ParseError> {
    let mut lines = bytes.split_inclusive(|byte| *byte == b'\n');
    let mut next_value = |line, prefix: &[u8]| {
        lines
            .next()
            .and_then(|bytes| bytes.strip_suffix(b"\n"))
            .and_then(|bytes| bytes.strip_prefix(prefix))
            .filter(|value| !value.is_empty())
            .ok_or(ParseError::Malformed(line))
    };
    let version = next_value(1, b"wsx-cut ")?;
    if version != b"1" {
        return Err(ParseError::UnknownVersion(version.to_vec()));
    }

    let unquote = |line, value| {
        c_unquote(value)
            .ok()
            .filter(|raw| !raw.is_empty() && !raw.contains(&0))
            .ok_or(ParseError::Malformed(line))
    };
    let source = unquote(2, next_value(2, b"source ")?)?;
    let tip = next_value(3, b"source-tip ")?;
    let hex_len = tip.len();
    let read_id = |line, value: &[u8]| {
        ObjectId::from_hex(value)
            .filter(|_| value.len() == hex_len)
            .ok_or(ParseError::Malformed(line))
    };
    let source_tip = read_id(3, tip)?;
    let pr_tip = read_id(4, next_value(4, b"pr-tip ")?)?;
    let base = read_id(5, next_value(5, b"base ")?)?;

    let mut scope = None;
    let mut entries = Vec::new();
    for (line, bytes) in (6..).zip(lines) {
        let malformed = || ParseError::Malformed(line);
        let bytes = bytes.strip_suffix(b"\n").ok_or_else(malformed)?;
        let mut fields = bytes.splitn(2, |byte| *byte == b' ');
        let keyword = fields.next().unwrap_or_default();
        let value = fields.next().ok_or_else(malformed)?;
        let entry = match keyword {
            b"scope" if line == 6 => {
                scope = Some(unquote(line, value)?);
                continue;
            }
            b"pick" => {
                let mut ids = value.splitn(2, |byte| *byte == b' ');
                let source = read_id(line, ids.next().unwrap_or_default())?;
                let commit = read_id(line, ids.next().ok_or_else(malformed)?)?;
                Entry::Pick(Replayed { source, commit })
            }
            b"drop" => Entry::Drop(read_id(line, value)?),
            b"applied" => Entry::Applied(read_id(line, value)?),
            b"landed" => Entry::Landed(read_id(line, value)?),
            _ => return Err(malformed()),
        };
        entries.push(entry);
    }

    Ok(Record {
        source,
        source_tip,
        pr_tip,
        base,
        scope,
        entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(digit: &str) -> ObjectId {
        ObjectId::for_test(&digit.repeat(40))
    }

    #[test]
    fn a_written_record_parses_back() {
        let bytes = encode(
            b"work/new\nline-\xe9",
            &id("1"),
            &id("2"),
            &id("3"),
            Some(b"phase-9"),
            &[
                Entry::Pick(Replayed {
                    source: id("4"),
                    commit: id("2"),
                }),
                Entry::Drop(id("5")),
                Entry::Applied(id("1")),
            ],
        );
        assert_eq!(
            parse(&bytes),
            Ok(Record {
                source: b"work/new\nline-\xe9".to_vec(),
                source_tip: id("1"),
                pr_tip: id("2"),
                base: id("3"),
                scope: Some(b"phase-9".to_vec()),
                entries: vec![
                    Entry::Pick(Replayed {
                        source: id("4"),
                        commit: id("2")
                    }),
                    Entry::Drop(id("5")),
                    Entry::Applied(id("1")),
                ],
            }),
        );
    }

    #[test]
    fn a_record_with_a_landed_commit_parses_back() {
        let entries = [
            Entry::Pick(Replayed {
                source: id("4"),
                commit: id("2"),
            }),
            Entry::Landed(id("6")),
        ];
        let landed = Entry::Landed(id("6"));
        assert_eq!(landed.skipped(), Some((&id("6"), "landed")));
        assert_eq!(landed.source(), &id("6"));
        let bytes = encode(
            b"feature/phase-1",
            &id("1"),
            &id("2"),
            &id("3"),
            Some(b"1"),
            &entries,
        );
        assert!(
            bytes.ends_with(format!("landed {}\n", id("6")).as_bytes()),
            "{}",
            String::from_utf8_lossy(&bytes)
        );
        assert_eq!(
            parse(&bytes),
            Ok(Record {
                source: b"feature/phase-1".to_vec(),
                source_tip: id("1"),
                pr_tip: id("2"),
                base: id("3"),
                scope: Some(b"1".to_vec()),
                entries: entries.into(),
            }),
        );
    }

    #[test]
    fn parse_refuses_an_unknown_version() {
        assert_eq!(
            parse(b"wsx-cut 2\n"),
            Err(ParseError::UnknownVersion(b"2".to_vec()))
        );
    }

    #[test]
    fn parse_refuses_a_blob_that_is_not_a_record() {
        assert_eq!(parse(b"other format\n"), Err(ParseError::Malformed(1)));
    }

    #[test]
    fn parse_refuses_a_truncated_record() {
        let mut bytes = encode(
            b"feature/topic",
            &id("1"),
            &id("2"),
            &id("3"),
            None,
            &[Entry::Pick(Replayed {
                source: id("1"),
                commit: id("2"),
            })],
        );
        bytes.truncate(bytes.len() - 5);
        assert_eq!(parse(&bytes), Err(ParseError::Malformed(6)));
    }
}
