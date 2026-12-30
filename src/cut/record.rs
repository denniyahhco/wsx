//! The version 1 cut record, stored as a git blob.

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::os::unix::ffi::OsStrExt;
use std::{fs, io};

use crate::git::{
    self, BlobRead, ExactRef, Git, ObjectId, RefRecord, Repo, c_quote, c_unquote,
    check_full_ref_name,
};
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
    match repo.exact_ref(git, &record_ref) {
        Ok(ExactRef::Absent) => Ok(None),
        Ok(ExactRef::Symbolic(target)) => Err(invalid(branch, CutRecordProblem::Symbolic(target))),
        Ok(ExactRef::Direct(id)) => read_blob(repo, git, branch, &id).map(Some),
        Err(err) if invalid_record_ref(&err, &record_ref) => {
            Err(invalid(branch, CutRecordProblem::Unreadable(err)))
        }
        Err(err) => Err(err.into()),
    }
}

/// The error for the cut record of `branch`, which exists and has `problem`.
fn invalid(branch: &[u8], problem: CutRecordProblem) -> model::Error {
    model::Error::CutRecordInvalid {
        branch: branch.to_vec(),
        record_ref: record_ref(branch),
        problem: Box::new(problem),
    }
}

/// The record in the blob `id`, which the cut record ref of `branch` holds.
fn read_blob(repo: &Repo, git: &Git, branch: &[u8], id: &ObjectId) -> Result<Record, model::Error> {
    let bytes = match repo.read_blob(git, id)? {
        BlobRead::Found(bytes) => bytes,
        BlobRead::Missing => return Err(invalid(branch, CutRecordProblem::Missing)),
        BlobRead::NotABlob => return Err(invalid(branch, CutRecordProblem::NotABlob)),
    };
    parse(&bytes).map_err(|err| {
        let problem = match err {
            ParseError::UnknownVersion(version) => CutRecordProblem::UnknownVersion(version),
            ParseError::Malformed(line) => CutRecordProblem::Malformed(line),
        };
        invalid(branch, problem)
    })
}

/// One recorded cut: the PR branch its ref names, and the source branch and
/// source tip its record holds. Branch names are short.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecordedCut {
    pub pr_branch: Vec<u8>,
    pub source: Vec<u8>,
    pub source_tip: ObjectId,
}

impl RecordedCut {
    fn new(pr_branch: &[u8], record: Record) -> RecordedCut {
        RecordedCut {
            pr_branch: pr_branch.to_vec(),
            source: record.source,
            source_tip: record.source_tip,
        }
    }
}

/// Every cut record, in byte order of the PR branch, or the error of one that
/// cannot be read, never the rest without it. `git for-each-ref` leaves out a
/// corrupt or empty loose ref and a dangling symbolic one, so each loose file
/// it did not list is read by name (`read_record`).
pub(crate) fn read_all(repo: &Repo, git: &Git) -> Result<Vec<RecordedCut>, model::Error> {
    let listing = repo.list_refs(git, &[CUT_RECORD_PREFIX.to_vec()])?;
    read_listed_and_loose(repo, git, listing)
}

/// `read_all` after git's `listing` of the record refs. A record made since
/// the listing is read too, and one deleted since is skipped when only its
/// loose file was seen.
fn read_listed_and_loose(
    repo: &Repo,
    git: &Git,
    listing: Vec<RefRecord>,
) -> Result<Vec<RecordedCut>, model::Error> {
    let mut cuts = Vec::new();
    let mut listed = BTreeSet::new();
    for RefRecord { name, id, symref } in listing {
        let Some(branch) = name.strip_prefix(CUT_RECORD_PREFIX) else {
            continue;
        };
        if let Some(target) = symref {
            return Err(invalid(branch, CutRecordProblem::Symbolic(target)));
        }
        // One blob at a time: the batch read fails as a whole on an object
        // that is no blob.
        let record = read_blob(repo, git, branch, &id)?;
        cuts.push(RecordedCut::new(branch, record));
        listed.insert(branch.to_vec());
    }
    for branch in loose_names(repo)? {
        // A name git allows no ref to have, such as a leftover `.lock` file.
        if listed.contains(&branch) || check_full_ref_name(&record_ref(&branch)).is_err() {
            continue;
        }
        if let Some(record) = read_record(repo, git, &branch)? {
            cuts.push(RecordedCut::new(&branch, record));
        }
    }
    cuts.sort_by(|a, b| a.pr_branch.cmp(&b.pr_branch));
    Ok(cuts)
}

/// The path below `refs/wsx/cut/` of every entry there that is no directory,
/// in no order. The common dir holds them, so every worktree has the same
/// ones. A symlink below it is an entry and is never followed; one to a
/// directory is refused, since git reads the records behind it but leaves out
/// a corrupt one (IN-04). A directory that is missing, or goes away during the
/// walk, holds nothing; any other failure to list one is `git::Error::Io`
/// naming it.
fn loose_names(repo: &Repo) -> Result<Vec<Vec<u8>>, model::Error> {
    let root = repo.common_dir().join(OsStr::from_bytes(CUT_RECORD_PREFIX));
    let mut names = Vec::new();
    let mut pending = vec![Vec::new()];
    while let Some(below) = pending.pop() {
        let dir = root.join(OsStr::from_bytes(&below));
        let failed = |source| git::Error::Io {
            what: format!("list {}", dir.display()),
            source,
        };
        let entries = match fs::read_dir(&dir) {
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            entries => entries.map_err(failed)?,
        };
        for entry in entries {
            let entry = entry.map_err(failed)?;
            let mut name = below.clone();
            name.extend_from_slice(entry.file_name().as_bytes());
            match entry.file_type() {
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                Err(err) => return Err(failed(err).into()),
                Ok(kind) if kind.is_symlink() && entry.path().is_dir() => {
                    return Err(invalid(&name, CutRecordProblem::LinkedDirectory));
                }
                Ok(kind) if kind.is_dir() => {
                    name.push(b'/');
                    pending.push(name);
                }
                Ok(_) => names.push(name),
            }
        }
    }
    Ok(names)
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
    use std::path::{Path, PathBuf};

    use crate::git::testing::{self, Scratch, git_ok, write};

    use super::*;

    fn id(digit: &str) -> ObjectId {
        ObjectId::for_test(&digit.repeat(40))
    }

    /// A repository with no commit and no ref, and how wsx opens it.
    struct Fixture {
        scratch: Scratch,
        dir: PathBuf,
        repo: Repo,
        git: Git,
    }

    impl Fixture {
        fn new(name: &str) -> Fixture {
            let scratch = Scratch::new(name).expect("scratch");
            let dir = scratch.root.join("repo");
            fs::create_dir(&dir).expect("create the repository directory");
            git_ok(&scratch, &dir, ["init", "-q", "-b", "main"]).expect("git init");
            let repo = Repo::discover(&dir).expect("discover the fixture");
            let git = Git::for_repo(scratch.env.clone(), &repo);
            Fixture {
                scratch,
                dir,
                repo,
                git,
            }
        }

        /// Runs git with raw-byte arguments and returns its stdout.
        fn run(&self, args: &[&[u8]]) -> Vec<u8> {
            let args = args.iter().map(|arg| OsStr::from_bytes(arg));
            git_ok(&self.scratch, &self.dir, args).unwrap_or_else(|err| panic!("{err}"))
        }

        /// Stores `bytes` as a blob and points the record of `branch` at it.
        fn store(&self, branch: &[u8], bytes: &[u8]) {
            let blob = self.scratch.root.join("blob");
            write(&blob, bytes).expect("write the blob's content");
            let id = self.run(&[b"hash-object", b"-w", blob.as_os_str().as_bytes()]);
            self.run(&[b"update-ref", &record_ref(branch), id.trim_ascii_end()]);
        }

        /// Stores an intact record of `cut`.
        fn store_cut(&self, cut: &RecordedCut) {
            let bytes = encode(
                &cut.source,
                &cut.source_tip,
                &id("2"),
                &id("3"),
                None,
                None,
                &[],
            );
            self.store(&cut.pr_branch, &bytes);
        }

        /// The loose file of the record of `branch`.
        fn loose(&self, branch: &[u8]) -> PathBuf {
            let common = self.repo.common_dir();
            common.join(OsStr::from_bytes(&record_ref(branch)))
        }

        fn read_all(&self) -> Result<Vec<RecordedCut>, model::Error> {
            read_all(&self.repo, &self.git)
        }
    }

    fn cut(pr_branch: &[u8], source: &[u8], tip: &str) -> RecordedCut {
        RecordedCut {
            pr_branch: pr_branch.to_vec(),
            source: source.to_vec(),
            source_tip: id(tip),
        }
    }

    /// Each broken record beside an intact one fails the read, naming the
    /// broken one, whether or not `git for-each-ref` lists it. The control
    /// is the same repository without the broken record, before and after.
    #[test]
    fn every_broken_record_fails_the_read() {
        if testing::rerun_scrubbed() {
            return;
        }
        /// Makes the broken record at this loose file.
        type Make<'a> = &'a dyn Fn(&Path);
        /// Whether the problem is the one the case has.
        type Expected<'a> = &'a dyn Fn(&CutRecordProblem) -> bool;

        const BROKEN: &[u8] = b"feature/broken";
        const INTACT: &[u8] = b"intact";
        let fixture = Fixture::new("record-broken");
        let intact = cut(INTACT, b"work/a", "1");
        fixture.store_cut(&intact);
        let tree = fixture.run(&[b"write-tree"]);
        let full = record_ref(BROKEN);
        let symbolic = |target: &[u8]| {
            fixture.run(&[b"symbolic-ref", &full, &record_ref(target)]);
        };
        let is_symbolic = |problem: &CutRecordProblem, target: &[u8]| matches!(problem, CutRecordProblem::Symbolic(named) if *named == record_ref(target));
        let unreadable =
            |problem: &CutRecordProblem| matches!(problem, CutRecordProblem::Unreadable(_));

        let cases: [(&str, Make, Expected); 8] = [
            (
                "garbage",
                &|path| write(path, b"garbage\n").unwrap(),
                &unreadable,
            ),
            ("empty", &|path| write(path, b"").unwrap(), &unreadable),
            ("dangling", &|_| symbolic(b"nowhere"), &|problem| {
                is_symbolic(problem, b"nowhere")
            }),
            ("symbolic", &|_| symbolic(INTACT), &|problem| {
                is_symbolic(problem, INTACT)
            }),
            // git may list a ref whose object is missing or leave it out.
            (
                "missing object",
                &|path| write(path, format!("{}\n", id("1")).as_bytes()).unwrap(),
                &|problem| {
                    matches!(
                        problem,
                        CutRecordProblem::Missing | CutRecordProblem::Unreadable(_)
                    )
                },
            ),
            (
                "tree",
                &|_| {
                    fixture.run(&[b"update-ref", &full, tree.trim_ascii_end()]);
                },
                &|problem| matches!(problem, CutRecordProblem::NotABlob),
            ),
            (
                "malformed",
                &|_| fixture.store(BROKEN, b"wsx-cut 1\nsource\n"),
                &|problem| matches!(problem, CutRecordProblem::Malformed(2)),
            ),
            (
                "unknown version",
                &|_| fixture.store(BROKEN, b"wsx-cut 2\n"),
                &|problem| matches!(problem, CutRecordProblem::UnknownVersion(found) if found == b"2"),
            ),
        ];
        let control = |when: &str| {
            let read = fixture.read_all();
            let cuts = read.unwrap_or_else(|err| panic!("{when}: the intact record: {err}"));
            assert_eq!(cuts, std::slice::from_ref(&intact), "{when}");
        };
        control("before any broken record");
        for (case, make, expected) in cases {
            let path = fixture.loose(BROKEN);
            make(&path);
            match fixture.read_all() {
                Err(model::Error::CutRecordInvalid {
                    branch,
                    record_ref,
                    problem,
                }) => {
                    assert_eq!(branch, BROKEN, "{case}: {problem:?}");
                    assert_eq!(record_ref, full, "{case}: {problem:?}");
                    assert!(expected(&problem), "{case}: {problem:?}");
                }
                other => panic!("{case} record: expected CutRecordInvalid, got {other:?}"),
            }
            fs::remove_file(&path).unwrap_or_else(|err| panic!("{case}: remove it: {err}"));
            control(case);
        }
    }

    /// No record directory is no record. Intact records come back in byte
    /// order of the PR branch, where `-` sorts before `/`, read from loose
    /// files and from `packed-refs`.
    #[test]
    fn intact_records_are_read_in_name_order() {
        if testing::rerun_scrubbed() {
            return;
        }
        let fixture = Fixture::new("record-order");
        assert!(!fixture.loose(b"").exists());
        assert_eq!(fixture.read_all().expect("no record directory"), []);

        let ordered = [
            cut(b"a-b", b"work/dash", "4"),
            cut(b"a/b", b"work/slash", "5"),
            cut(b"feature/a/b", b"work/line\nfeed", "6"),
            cut(b"z\xe9", b"work/\xe9", "7"),
        ];
        for index in [2, 0, 3, 1] {
            fixture.store_cut(&ordered[index]);
        }
        let loose = || {
            ordered
                .iter()
                .filter(|cut| fixture.loose(&cut.pr_branch).exists())
                .count()
        };
        assert_eq!(loose(), ordered.len());
        assert_eq!(fixture.read_all().expect("loose records"), ordered);
        // Records made after git's listing are found by the sweep, and are
        // still returned in order.
        let since = read_listed_and_loose(&fixture.repo, &fixture.git, Vec::new());
        assert_eq!(since.expect("records made since the listing"), ordered);

        fixture.run(&[b"pack-refs", b"--all"]);
        assert_eq!(loose(), 0, "git pack-refs --all left a loose record");
        assert_eq!(fixture.read_all().expect("packed records"), ordered);
    }

    /// A lock file git left behind is no valid ref name, so it is no record.
    #[test]
    fn a_leftover_lock_file_is_no_record() {
        if testing::rerun_scrubbed() {
            return;
        }
        let fixture = Fixture::new("record-lock");
        let intact = cut(b"feature/a", b"work/a", "1");
        fixture.store_cut(&intact);
        for name in [&b"x.lock"[..], b"feature/a.lock"] {
            write(&fixture.loose(name), b"").expect("write the lock file");
        }
        assert_eq!(fixture.read_all().expect("the intact record"), [intact]);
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
