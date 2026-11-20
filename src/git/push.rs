//! The ref lines git hands a pre-push hook on stdin (githooks(5)): one line
//! per ref the push updates, `<local ref> SP <local id> SP <remote ref> SP
//! <remote id> LF`, with all zeros for a delete (local id) or a ref the
//! remote lacks (remote id).
//!
//! Each line splits from the right into exactly four fields, so the local
//! ref, whatever the user typed as a refspec source, may hold a space. The
//! local ref is dropped once it is known to be there: the guard reads the
//! pushed commit by its id and judges the destination by the remote ref.
//! Every id is validated here, as every id a git child prints is, so nothing
//! from stdin reaches a git argv unchecked.

use super::refs::check_full_ref_name;
use super::repo::Repo;
use super::{Error, ObjectId, shown};

/// One ref a push updates, as git names it to a pre-push hook.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushUpdate {
    /// The full name of the ref the push updates on the remote.
    pub remote_ref: Vec<u8>,
    /// What the push sets it to; `None` for a delete.
    pub new: Option<ObjectId>,
    /// What the remote holds there; `None` when it lacks the ref.
    pub old: Option<ObjectId>,
}

impl Repo {
    /// The updates `input`, git's pre-push stdin, names, in its order, with
    /// every id at this repository's hash length. A line that does not parse
    /// is `Error::PushInputInvalid` naming its 1-based number, never a
    /// shorter list.
    pub fn push_updates(&self, input: &[u8]) -> Result<Vec<PushUpdate>, Error> {
        let hex_len = self.repo.object_hash().len_in_hex();
        parse_push_lines(input, hex_len)
            .map_err(|(line, problem)| Error::PushInputInvalid { line, problem })
    }
}

/// The updates in `input` with ids of `hex_len` lowercase hex digits, or the
/// 1-based number of the first line that does not parse and why. Empty
/// input is no update; any other input ends in LF.
fn parse_push_lines(input: &[u8], hex_len: usize) -> Result<Vec<PushUpdate>, (usize, String)> {
    if input.is_empty() {
        return Ok(Vec::new());
    }
    let Some(body) = input.strip_suffix(b"\n") else {
        let last = input.iter().filter(|byte| **byte == b'\n').count() + 1;
        return Err((last, "it does not end in a newline".to_owned()));
    };
    body.split(|byte| *byte == b'\n')
        .enumerate()
        .map(|(index, line)| parse_line(line, hex_len).map_err(|problem| (index + 1, problem)))
        .collect()
}

/// One ref line, split from the right into its four fields.
fn parse_line(line: &[u8], hex_len: usize) -> Result<PushUpdate, String> {
    let fields: Vec<&[u8]> = line.rsplitn(4, |byte| *byte == b' ').collect();
    let [old, remote_ref, new, local_ref] = fields[..] else {
        return Err(format!("{} space-separated fields, not 4", fields.len()));
    };
    if local_ref.is_empty() {
        return Err("the local ref is empty".to_owned());
    }
    let new = parse_id(new, hex_len, "local")?;
    let old = parse_id(old, hex_len, "remote")?;
    check_full_ref_name(remote_ref).map_err(|_| {
        format!(
            "the remote ref {} is not a full ref name",
            shown(remote_ref)
        )
    })?;
    Ok(PushUpdate {
        remote_ref: remote_ref.to_vec(),
        new,
        old,
    })
}

/// The `side` id field: exactly `hex_len` lowercase hex digits, all zeros
/// meaning `None`.
fn parse_id(field: &[u8], hex_len: usize, side: &str) -> Result<Option<ObjectId>, String> {
    let lower_hex = field
        .iter()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if field.len() != hex_len || !lower_hex {
        return Err(format!(
            "the {side} id {} is not {hex_len} lowercase hex digits",
            shown(field)
        ));
    }
    if field.iter().all(|byte| *byte == b'0') {
        return Ok(None);
    }
    ObjectId::from_hex(field)
        .map(Some)
        .ok_or_else(|| format!("the {side} id {} is not an object id", shown(field)))
}

#[cfg(test)]
mod tests {
    use super::super::testing::{self, Scratch, T0, commit_all, git_ok, write};
    use super::super::{Error, ObjectId};
    use super::{PushUpdate, Repo, parse_push_lines};

    /// A 40-digit id of `digit`.
    fn id40(digit: char) -> String {
        digit.to_string().repeat(40)
    }

    /// The updates `input` names at SHA-1 length; fails the test on Err.
    fn parsed(input: &str) -> Vec<PushUpdate> {
        parse_push_lines(input.as_bytes(), 40).unwrap_or_else(|err| panic!("{err:?}"))
    }

    /// The refusal of `input` at `hex_len`; fails the test when it parses.
    fn refused(input: &str, hex_len: usize) -> (usize, String) {
        match parse_push_lines(input.as_bytes(), hex_len) {
            Ok(updates) => panic!("{input:?} parsed as {updates:?}"),
            Err(err) => err,
        }
    }

    /// An up-to-date push gives the hook no line: zero updates.
    #[test]
    fn empty_input_is_no_update() {
        assert_eq!(parsed(""), Vec::new());
    }

    /// The local ref is whatever the refspec source was, spaces included.
    #[test]
    fn a_line_splits_from_the_right() {
        let line = format!(
            "HEAD@{{1 second ago}} {} refs/heads/x {}\n",
            id40('a'),
            id40('b')
        );
        assert_eq!(
            parsed(&line),
            [PushUpdate {
                remote_ref: b"refs/heads/x".to_vec(),
                new: Some(ObjectId::for_test(&id40('a'))),
                old: Some(ObjectId::for_test(&id40('b'))),
            }]
        );
    }

    /// All zeros is no object: a delete on the local side, a ref the remote
    /// lacks on the remote side.
    #[test]
    fn zero_ids_are_a_delete_and_a_new_ref() {
        let input = format!(
            "(delete) {zero} refs/heads/gone {a}\nrefs/heads/new {a} refs/heads/new {zero}\n",
            zero = id40('0'),
            a = id40('a')
        );
        let updates = parsed(&input);
        assert_eq!(
            (updates[0].new.clone(), updates[0].old.clone()),
            (None, Some(ObjectId::for_test(&id40('a'))))
        );
        assert_eq!(
            (updates[1].new.clone(), updates[1].old.clone()),
            (Some(ObjectId::for_test(&id40('a'))), None)
        );
    }

    /// An id is exactly the repository's hash length.
    #[test]
    fn ids_must_have_the_repository_length() {
        let line = |new: String| format!("refs/heads/x {new} refs/heads/x {}\n", id40('0'));
        for digits in [39, 41] {
            let (number, problem) = refused(&line("a".repeat(digits)), 40);
            assert_eq!(number, 1, "{digits} digits");
            assert!(problem.contains("40 lowercase hex digits"), "{problem}");
        }
        let sha256_line =
            |new: String| format!("refs/heads/x {new} refs/heads/x {}\n", "0".repeat(64));
        let (number, problem) = refused(&sha256_line(id40('a')), 64);
        assert_eq!(number, 1);
        assert!(problem.contains("64 lowercase hex digits"), "{problem}");
        let accepted = parse_push_lines(sha256_line("a".repeat(64)).as_bytes(), 64)
            .unwrap_or_else(|err| panic!("{err:?}"));
        assert_eq!(accepted[0].new, Some(ObjectId::for_test(&"a".repeat(64))));
    }

    /// git prints ids in lowercase; an uppercase id is refused, naming the
    /// line.
    #[test]
    fn uppercase_hex_is_refused() {
        let input = format!(
            "refs/heads/a {a} refs/heads/a {zero}\nrefs/heads/b {upper} refs/heads/b {zero}\n",
            a = id40('a'),
            upper = id40('A'),
            zero = id40('0')
        );
        let (number, problem) = refused(&input, 40);
        assert_eq!(number, 2);
        assert!(problem.contains("local id"), "{problem}");
    }

    /// Every line git writes ends in LF, the last one included.
    #[test]
    fn a_missing_final_newline_is_refused() {
        let input = format!("refs/heads/a {} refs/heads/a {}", id40('a'), id40('0'));
        let (number, problem) = refused(&input, 40);
        assert_eq!(number, 1);
        assert!(problem.contains("newline"), "{problem}");
    }

    /// A line is four fields.
    #[test]
    fn a_line_with_three_fields_is_refused() {
        let input = format!("{} refs/heads/a {}\n", id40('a'), id40('0'));
        let (number, problem) = refused(&input, 40);
        assert_eq!(number, 1);
        assert!(problem.contains("3 space-separated fields"), "{problem}");
    }

    /// The remote ref is a full ref name.
    #[test]
    fn a_remote_ref_that_is_not_a_full_ref_name_is_refused() {
        let input = format!(
            "refs/heads/a {a} refs/heads/a {zero}\nrefs/heads/b {a} refs/heads/b..c {zero}\n",
            a = id40('a'),
            zero = id40('0')
        );
        let (number, problem) = refused(&input, 40);
        assert_eq!(number, 2);
        assert!(problem.contains("refs/heads/b..c"), "{problem}");
    }

    /// `Repo::push_updates` takes the hash length from the repository: in a
    /// SHA-256 repository a 64-digit id parses and a 40-digit one is refused
    /// as `Error::PushInputInvalid`.
    #[test]
    fn push_updates_reads_the_repository_hash_length() {
        if testing::rerun_scrubbed() {
            return;
        }
        let scratch = Scratch::new("push-sha256").expect("scratch");
        let repo_dir = scratch.root.join("repo");
        let repo_arg = repo_dir.to_str().expect("UTF-8 scratch path");
        git_ok(
            &scratch,
            &scratch.root,
            ["init", "-q", "--object-format=sha256", repo_arg],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        write(&repo_dir.join("a.txt"), b"a\n").expect("write a.txt");
        commit_all(&scratch, &repo_dir, "first", T0).expect("commit");
        let repo = Repo::discover(&repo_dir).expect("discover a SHA-256 repository");

        let long = format!(
            "refs/heads/x {} refs/heads/x {}\n",
            "a".repeat(64),
            "0".repeat(64)
        );
        let updates = repo.push_updates(long.as_bytes()).expect("a SHA-256 line");
        assert_eq!(updates.len(), 1);
        let short = format!("refs/heads/x {} refs/heads/x {}\n", id40('a'), id40('0'));
        match repo.push_updates(short.as_bytes()) {
            Err(Error::PushInputInvalid { line: 1, problem }) => {
                assert!(problem.contains("64 lowercase hex digits"), "{problem}");
            }
            other => panic!("a SHA-1 line in a SHA-256 repository gave {other:?}"),
        }
    }
}
