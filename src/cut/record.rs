//! The version 1 cut record, stored as a git blob.

use std::fmt::Write as _;

use crate::git::{self, BlobRead, ExactRef, Git, ObjectId, Repo, c_quote, c_unquote};
use crate::model::{self, CUT_RECORD_PREFIX, CutRecordProblem};

use super::Replayed;

/// The disposition of a source commit: each selected commit in range order,
/// then each commit left out under `--allow-incomplete` (D-06), then each
/// left-out commit proven landed on the base (D-05).
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Entry {
    Pick(Replayed),
    Drop(ObjectId),
    Applied(ObjectId),
    /// A commit the scoped cut left out whose non-personal change a trial
    /// replay proves is already on the fetched base.
    Landed(ObjectId),
    /// A commit the scoped cut left out under `--allow-incomplete`, its
    /// change not proven on the base (D-06).
    LeftOut(ObjectId),
}

impl Entry {
    /// The source commit, whatever became of it.
    pub(super) fn source(&self) -> &ObjectId {
        match self {
            Self::Pick(pick) => &pick.source,
            Self::Drop(id) | Self::Applied(id) | Self::Landed(id) | Self::LeftOut(id) => id,
        }
    }

    /// The commit and the word its skipped-commit line uses. A left-out
    /// commit has none here: its line carries the reason
    /// (`report::left_out_commits`).
    pub(super) fn skipped(&self) -> Option<(&ObjectId, &'static str)> {
        match self {
            Self::Pick(_) | Self::LeftOut(_) => None,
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

/// A record for the commits a successful cut replayed: the header, the
/// optional `scope` line, the optional `reason` line (the
/// `--allow-incomplete` reason, C-quoted so it stays on one line), then one
/// line per entry.
pub(super) fn encode(
    source: &[u8],
    source_tip: &ObjectId,
    pr_tip: &ObjectId,
    base: &ObjectId,
    scope: Option<&[u8]>,
    reason: Option<&[u8]>,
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
    if let Some(reason) = reason {
        writeln!(text, "reason {}", String::from_utf8_lossy(&c_quote(reason)))
            .expect("writing to a String");
    }
    for entry in entries {
        match entry {
            Entry::Pick(pick) => writeln!(text, "pick {} {}", pick.source, pick.commit),
            Entry::Drop(id) => writeln!(text, "drop {id}"),
            Entry::Applied(id) => writeln!(text, "applied {id}"),
            Entry::Landed(id) => writeln!(text, "landed {id}"),
            Entry::LeftOut(id) => writeln!(text, "left-out {id}"),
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
    /// The `--allow-incomplete` reason, present when commits were left out.
    pub(super) reason: Option<Vec<u8>>,
    pub(super) entries: Vec<Entry>,
}

/// A record format the reader cannot interpret.
#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    UnknownVersion(Vec<u8>),
    Malformed(usize),
}

/// Read a version 1 record. A malformed line is numbered from 1. The
/// optional `scope` line is line 6, and the optional `reason` line comes
/// right after it: line 7 after a scope, line 6 without one. Either keyword
/// anywhere else is malformed.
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
    let mut reason = None;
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
            b"reason" if line == 6 + usize::from(scope.is_some()) => {
                reason = Some(unquote(line, value)?);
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
            b"left-out" => Entry::LeftOut(read_id(line, value)?),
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
        reason,
        entries,
    })
}

/// The cut record of `branch`: the ref named exactly
/// `refs/wsx/cut/<branch>` (`record_ref`), read by name with no lazy fetch
/// (`Repo::exact_ref`), holding a blob that parses as a version 1 record. No
/// record of that exact name is `None`, whatever lies below or beside it; a
/// record that exists but is symbolic (dangling or not), unreadable, missing
/// its object, not a blob or not a record it can read is
/// `model::Error::CutRecordInvalid` when Git identifies a defect in the
/// record. Other read failures retain their Git error. The recorded tips are
/// not compared with the branch: a branch stays a PR branch after it moves.
pub(crate) fn read_record(
    repo: &Repo,
    git: &Git,
    branch: &[u8],
) -> Result<Option<Record>, model::Error> {
    let record_ref = record_ref(branch);
    let invalid = |problem| model::Error::CutRecordInvalid {
        branch: branch.to_vec(),
        record_ref: record_ref.clone(),
        problem: Box::new(problem),
    };
    let id = match repo.exact_ref(git, &record_ref) {
        Ok(ExactRef::Absent) => return Ok(None),
        Ok(ExactRef::Symbolic(target)) => return Err(invalid(CutRecordProblem::Symbolic(target))),
        Ok(ExactRef::Direct(id)) => id,
        Err(err) if invalid_record_ref(&err, &record_ref) => {
            return Err(invalid(CutRecordProblem::Unreadable(err)));
        }
        Err(err) => return Err(err.into()),
    };
    let bytes = match repo.read_blob(git, &id)? {
        BlobRead::Found(bytes) => bytes,
        BlobRead::Missing => return Err(invalid(CutRecordProblem::Missing)),
        BlobRead::NotABlob => return Err(invalid(CutRecordProblem::NotABlob)),
    };
    match parse(&bytes) {
        Ok(record) => Ok(Some(record)),
        Err(ParseError::UnknownVersion(version)) => {
            Err(invalid(CutRecordProblem::UnknownVersion(version)))
        }
        Err(ParseError::Malformed(line)) => Err(invalid(CutRecordProblem::Malformed(line))),
    }
}

/// Git's exact-ref commands return these diagnostics in the C locale for
/// bad loose-ref contents and an unresolved object, respectively.
fn invalid_record_ref(err: &git::Error, record_ref: &[u8]) -> bool {
    let git::Error::GitFailed {
        argv,
        status,
        stderr,
    } = err
    else {
        return false;
    };
    let mut lines = stderr.split(|byte| *byte == b'\n');
    match (argv.get(2).and_then(|arg| arg.to_str()), status) {
        (Some("--exists"), Some(1)) => {
            lines.any(|line| line == b"error: failed to look up reference: Invalid argument")
        }
        (Some("--verify"), Some(128)) => {
            let prefix = [
                b"fatal: git show-ref: bad ref ".as_slice(),
                record_ref,
                b" (",
            ]
            .concat();
            lines.any(|line| line.starts_with(&prefix))
        }
        _ => false,
    }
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
            None,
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
                reason: None,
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
            None,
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
                reason: None,
                entries: entries.into(),
            }),
        );
    }

    #[test]
    fn a_record_with_left_out_commits_parses_back() {
        let entries = || {
            vec![
                Entry::Pick(Replayed {
                    source: id("4"),
                    commit: id("2"),
                }),
                Entry::LeftOut(id("5")),
                Entry::Landed(id("6")),
            ]
        };
        let left_out = Entry::LeftOut(id("5"));
        assert_eq!(left_out.source(), &id("5"));
        assert_eq!(left_out.skipped(), None);
        let record = |scope: Option<&[u8]>| {
            encode(
                b"feature/phase-1",
                &id("1"),
                &id("2"),
                &id("3"),
                scope,
                Some(b"docs: later\n"),
                &entries(),
            )
        };
        for (scope, reason_line) in [(Some(&b"1"[..]), 7), (None, 6)] {
            let bytes = record(scope);
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!(
                lines[reason_line - 1],
                "reason \"docs: later\\n\"",
                "{text}"
            );
            assert_eq!(
                lines[reason_line + 1],
                format!("left-out {}", id("5")),
                "{text}"
            );
            assert_eq!(
                parse(&bytes),
                Ok(Record {
                    source: b"feature/phase-1".to_vec(),
                    source_tip: id("1"),
                    pr_tip: id("2"),
                    base: id("3"),
                    scope: scope.map(<[u8]>::to_vec),
                    reason: Some(b"docs: later\n".to_vec()),
                    entries: entries(),
                }),
            );
            // A reason line anywhere else is malformed at its line: after an
            // entry, or a second time.
            let mut moved: Vec<&str> = lines.clone();
            let reason = moved.remove(reason_line - 1);
            moved.insert(reason_line, reason);
            let moved = format!("{}\n", moved.join("\n"));
            assert_eq!(
                parse(moved.as_bytes()),
                Err(ParseError::Malformed(reason_line + 1)),
                "{moved}"
            );
            let mut twice: Vec<&str> = lines.clone();
            twice.insert(reason_line, lines[reason_line - 1]);
            let twice = format!("{}\n", twice.join("\n"));
            assert_eq!(
                parse(twice.as_bytes()),
                Err(ParseError::Malformed(reason_line + 1)),
                "{twice}"
            );
        }
        // A reason line before the scope line leaves the scope line out of
        // place.
        let mut before_scope: Vec<&str> = Vec::new();
        let bytes = record(Some(b"1"));
        let text = String::from_utf8_lossy(&bytes).into_owned();
        before_scope.extend(text.lines());
        before_scope.swap(5, 6);
        let before_scope = format!("{}\n", before_scope.join("\n"));
        assert_eq!(
            parse(before_scope.as_bytes()),
            Err(ParseError::Malformed(7)),
            "{before_scope}"
        );
        // A record without the new lines parses as before.
        let plain = encode(
            b"feature/phase-1",
            &id("1"),
            &id("2"),
            &id("3"),
            None,
            None,
            &[Entry::Drop(id("4"))],
        );
        assert_eq!(parse(&plain).map(|record| record.reason), Ok(None));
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
