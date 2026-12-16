//! Git children for the cut's isolated worktree and commit range.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStringExt;
use std::path::Path;
use std::process::Output;

use super::merge::{LOCALE_VAR, MERGE_DEADLINE, ids_on_lines};
use super::{Error, Git, ObjectId, Repo};

/// A pick either stages its changes or stops with git's original output.
pub(crate) enum Pick {
    Picked,
    Stopped {
        argv: Vec<OsString>,
        stderr: Vec<u8>,
    },
}

impl Pick {
    /// A stopped pick that the caller cannot continue.
    pub(crate) fn into_result(self) -> Result<(), Error> {
        match self {
            Self::Picked => Ok(()),
            Self::Stopped { argv, stderr } => Err(Error::GitFailed {
                argv,
                status: Some(1),
                stderr,
            }),
        }
    }
}

/// A commit, its parent IDs in Git's original order and its raw subject.
pub(crate) struct ReplayCommit {
    pub(crate) id: ObjectId,
    pub(crate) parents: Vec<ObjectId>,
    pub(crate) subject: Vec<u8>,
}

/// A Git-detected rename or copy, preserving the raw path bytes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PathMove {
    pub(crate) from: Vec<u8>,
    pub(crate) to: Vec<u8>,
    pub(crate) action: &'static str,
}

/// Read one NUL-separated raw log entry. Git indents every message line
/// and displays the first non-blank paragraph, folded to one line, as %s.
fn parse_replay_commit(record: &[u8]) -> Option<ReplayCommit> {
    let (headers, message) = match record.windows(2).position(|pair| pair == b"\n\n") {
        Some(end) => (&record[..end], &record[end + 2..]),
        None => {
            // Git omits the separator for empty messages. Only extended
            // headers such as gpgsig can have space-prefixed continuations.
            let headers = record.strip_suffix(b"\n").unwrap_or(record);
            let mut can_continue = false;
            for line in headers.split(|byte| *byte == b'\n') {
                if line.starts_with(b" ") {
                    if !can_continue {
                        return None;
                    }
                    continue;
                }
                let mut fields = line.splitn(2, |byte| *byte == b' ');
                let key = fields.next()?;
                fields.next()?;
                can_continue = !matches!(
                    key,
                    b"commit" | b"tree" | b"parent" | b"author" | b"committer" | b"encoding"
                );
            }
            (headers, &[][..])
        }
    };
    let mut headers = headers.split(|byte| *byte == b'\n');
    let id = ObjectId::from_hex(headers.next()?.strip_prefix(b"commit ")?)?;
    let parents = headers
        .filter_map(|line| line.strip_prefix(b"parent "))
        .map(ObjectId::from_hex)
        .collect::<Option<Vec<_>>>()?;
    let mut subject = Vec::new();
    for line in message.split_inclusive(|byte| *byte == b'\n') {
        let line = line.strip_prefix(b"    ")?.trim_ascii_end();
        if line.is_empty() {
            if subject.is_empty() {
                continue;
            }
            break;
        }
        if !subject.is_empty() {
            subject.push(b' ');
        }
        subject.extend_from_slice(line);
    }
    Some(ReplayCommit {
        id,
        parents,
        subject,
    })
}

impl Repo {
    /// The commits reachable only from `source`, with parents first.
    /// `history_read` excludes replacement objects, graft files and shallow boundaries.
    pub(crate) fn replay_range(
        &self,
        git: &Git,
        source: &ObjectId,
        excluded: &[&ObjectId],
    ) -> Result<Vec<ReplayCommit>, Error> {
        let mut args = os_args(&[
            "log",
            "--topo-order",
            "--reverse",
            "--no-notes",
            "--no-show-signature",
            "--no-decorate",
            "--no-color",
            "--no-patch",
            "--encoding=none",
            "-z",
            // Custom pretty formats can re-encode subjects even with
            // --encoding=none. Raw output retains the commit message bytes.
            "--pretty=raw",
            "--end-of-options",
        ]);
        args.push(source.to_string().into());
        args.extend(excluded.iter().map(|id| format!("^{id}").into()));
        let (argv, output) = self.history_read(git, args)?;
        let stdout = require_success(argv.clone(), output)?;
        if stdout.is_empty() {
            return Ok(Vec::new());
        }
        stdout
            .split(|byte| *byte == 0)
            .map(|record| {
                parse_replay_commit(record).ok_or_else(|| Error::GitBadOutput {
                    argv: argv.clone(),
                    problem: "invalid raw commit in replay history".to_owned(),
                })
            })
            .collect()
    }

    /// Read moves against the commit's parent, including copies from unchanged
    /// paths. Explicit detection options keep the result independent of diff
    /// configuration.
    pub(crate) fn renames_and_copies(
        &self,
        git: &Git,
        commit: &ObjectId,
    ) -> Result<Vec<PathMove>, Error> {
        let args = os_args(&[
            "diff-tree",
            "-r",
            "-z",
            "--root",
            "--no-commit-id",
            "--name-status",
            "-M",
            "-C",
            "--find-copies-harder",
            "-l0",
            "--no-ext-diff",
            "--ignore-submodules=none",
            &commit.to_string(),
            "--",
        ]);
        let (argv, output) = self.history_read(git, args)?;
        let stdout = require_success(argv.clone(), output)?;
        parse_path_moves(&stdout).ok_or_else(|| Error::GitBadOutput {
            argv,
            problem: "invalid paths in rename and copy output".to_owned(),
        })
    }

    /// The new names of the `touched` paths that `to` renames relative to
    /// `from`, in diff order (D-15): fidelity check 2 counts a PR path as
    /// explained when a replayed commit touched its rename source. `-M -l0`
    /// on the command line keeps detection independent of `diff.renames` and
    /// the rename limit; without `-C` a copy is an addition and explains
    /// nothing. The raw `-z` names are compared as bytes, never decoded.
    pub(crate) fn renamed_from_touched(
        &self,
        git: &Git,
        from: &ObjectId,
        to: &ObjectId,
        touched: &[Vec<u8>],
    ) -> Result<Vec<Vec<u8>>, Error> {
        let args = os_args(&[
            "diff-tree",
            "-r",
            "-z",
            "--no-commit-id",
            "--name-status",
            "-M",
            "-l0",
            "--no-ext-diff",
            "--no-textconv",
            "--no-relative",
            "--ignore-submodules=none",
            &from.to_string(),
            &to.to_string(),
            "--",
        ]);
        let (argv, output) = self.history_read(git, args)?;
        let stdout = require_success(argv.clone(), output)?;
        let moves = parse_path_moves(&stdout).ok_or_else(|| Error::GitBadOutput {
            argv,
            problem: "invalid paths in base rename output".to_owned(),
        })?;
        Ok(moves
            .into_iter()
            .filter(|entry| entry.action == "rename" && touched.contains(&entry.from))
            .map(|entry| entry.to)
            .collect())
    }

    /// Stage one commit with git's merge drivers and rerere configuration.
    pub(crate) fn cherry_pick(
        &self,
        git: &Git,
        worktree: &Path,
        id: &ObjectId,
        no_renames: bool,
    ) -> Result<Pick, Error> {
        let mut argv = os_args(&["cherry-pick", "--no-commit"]);
        if no_renames {
            argv.extend(os_args(&["-X", "no-renames"]));
        }
        argv.push(id.to_string().into());
        let output = replay_child(git, worktree, &argv)?;
        match output.status.code() {
            Some(0) => Ok(Pick::Picked),
            Some(1) => Ok(Pick::Stopped {
                argv,
                stderr: output.stderr,
            }),
            _ => Err(git_failed(argv, output)),
        }
    }

    /// The paths staged against HEAD, including unresolved paths.
    pub(crate) fn staged_paths(&self, git: &Git, worktree: &Path) -> Result<Vec<Vec<u8>>, Error> {
        let argv = os_args(&[
            "diff-index",
            "--cached",
            "--name-status",
            "-z",
            "--no-renames",
            "--ignore-submodules=none",
            "HEAD",
        ]);
        let stdout = require_success(argv.clone(), replay_child(git, worktree, &argv)?)?;
        parse_staged_paths(&stdout).map_err(|problem| Error::GitBadOutput { argv, problem })
    }

    /// Return the given paths to HEAD in the index, leaving other paths staged.
    pub(crate) fn unstage_paths(
        &self,
        git: &Git,
        worktree: &Path,
        paths: &[Vec<u8>],
    ) -> Result<(), Error> {
        if paths.is_empty() {
            return Ok(());
        }
        let mut input = Vec::new();
        for path in paths {
            input.extend_from_slice(path);
            input.push(0);
        }
        silence_hooks(git, worktree, |env| {
            git.run_with_input_within(
                worktree,
                [
                    "--literal-pathspecs",
                    "reset",
                    "-q",
                    "HEAD",
                    "--pathspec-from-file=-",
                    "--pathspec-file-nul",
                ],
                &input,
                env,
                MERGE_DEADLINE,
            )
        })?;
        Ok(())
    }

    /// Whether the staged tree still matches HEAD after the pick and strip.
    pub(crate) fn index_matches_head(&self, git: &Git, worktree: &Path) -> Result<bool, Error> {
        let argv = os_args(&[
            "diff-index",
            "--cached",
            "--quiet",
            "--ignore-submodules=none",
            "HEAD",
        ]);
        let output = replay_child(git, worktree, &argv)?;
        match output.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(git_failed(argv, output)),
        }
    }

    /// Commit the staged changes with the source's author and verbatim message.
    pub(crate) fn commit_like(
        &self,
        git: &Git,
        worktree: &Path,
        source: &ObjectId,
    ) -> Result<ObjectId, Error> {
        let argv = os_args(&[
            "commit",
            "-q",
            "-C",
            &source.to_string(),
            "--no-verify",
            "--cleanup=verbatim",
            "--allow-empty-message",
        ]);
        require_success(argv.clone(), replay_child(git, worktree, &argv)?)?;
        let argv = os_args(&["rev-parse", "--verify", "HEAD"]);
        let stdout = require_success(argv.clone(), replay_child(git, worktree, &argv)?)?;
        one_id(argv, &stdout)
    }

    /// Prepare the detached cut worktree for the next pick.
    pub(crate) fn reset_and_clean(&self, git: &Git, worktree: &Path) -> Result<(), Error> {
        for args in [
            &["reset", "-q", "--hard", "HEAD"][..],
            &["clean", "-fdxq"][..],
        ] {
            let argv = os_args(args);
            require_success(argv.clone(), replay_child(git, worktree, &argv)?)?;
        }
        Ok(())
    }

    /// Write a blob and return its new object ID.
    pub(crate) fn write_replay_blob(
        &self,
        git: &Git,
        cwd: &Path,
        bytes: &[u8],
    ) -> Result<ObjectId, Error> {
        let argv = os_args(&["hash-object", "-w", "--stdin"]);
        let stdout = git.run_with_input(cwd, &argv, bytes)?;
        one_id(argv, &stdout)
    }
}

fn parse_path_moves(stdout: &[u8]) -> Option<Vec<PathMove>> {
    if stdout.is_empty() {
        return Some(Vec::new());
    }
    let body = stdout.strip_suffix(b"\0")?;
    let mut fields = body.split(|byte| *byte == 0);
    let mut moves = Vec::new();
    while let Some(status) = fields.next() {
        let from = fields.next().filter(|path| !path.is_empty())?;
        let action = match status {
            [b'R', score @ ..] if similarity_score(score) => "rename",
            [b'C', score @ ..] if similarity_score(score) => "copy",
            b"A" | b"D" | b"M" | b"T" => continue,
            _ => return None,
        };
        let to = fields.next().filter(|path| !path.is_empty())?;
        moves.push(PathMove {
            from: from.to_vec(),
            to: to.to_vec(),
            action,
        });
    }
    Some(moves)
}

fn similarity_score(raw: &[u8]) -> bool {
    std::str::from_utf8(raw)
        .ok()
        .and_then(|score| score.parse::<u8>().ok())
        .is_some_and(|score| score <= 100 && raw.iter().all(u8::is_ascii_digit))
}

/// The paths of `--name-status -z --no-renames` output, as raw bytes in
/// git's order: one status letter (`A`, `D`, `M`, `T` or `U`) and one
/// non-empty path per record, each field ended by NUL. Anything else, a
/// rename or copy record included, is `Err` naming the output. Shared by
/// replay's `staged_paths` and the commit guard's `commit_staged_paths`.
pub(super) fn parse_staged_paths(stdout: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    if stdout.is_empty() {
        return Ok(Vec::new());
    }
    let body = stdout.strip_suffix(b"\0").ok_or_else(|| {
        format!(
            "expected NUL-terminated staged paths: {}",
            stdout.escape_ascii()
        )
    })?;
    let mut fields = body.split(|byte| *byte == 0);
    let mut paths = Vec::new();
    while let Some(status) = fields.next() {
        let path = fields.next();
        match (status, path) {
            (b"A" | b"D" | b"M" | b"T" | b"U", Some(path)) if !path.is_empty() => {
                paths.push(path.to_vec());
            }
            _ => {
                return Err(format!(
                    "invalid staged path record: {}",
                    stdout.escape_ascii()
                ));
            }
        }
    }
    Ok(paths)
}

pub(super) fn replay_child(git: &Git, cwd: &Path, argv: &[OsString]) -> Result<Output, Error> {
    silence_hooks(git, cwd, |env| {
        git.run_output_within(cwd, argv, &[], env, MERGE_DEADLINE)
    })
}

const REPLAY_HOOK_CONFIG: &[(&str, &str)] = &[
    ("core.hooksPath", "/dev/null"),
    ("hook.post-checkout.enabled", "false"),
    ("hook.post-index-change.enabled", "false"),
    ("hook.prepare-commit-msg.enabled", "false"),
    ("hook.post-commit.enabled", "false"),
];

/// Silence hooks from both sources only on a temporary replay child.
fn silence_hooks<T>(
    git: &Git,
    cwd: &Path,
    run: impl FnOnce(&[(&str, &OsStr)]) -> Result<T, Error>,
) -> Result<T, Error> {
    const COUNT: &str = "GIT_CONFIG_COUNT";
    const PARAMETERS: &str = "GIT_CONFIG_PARAMETERS";
    let inherited = git
        .inherited_var(cwd, COUNT)?
        .and_then(|count| count.to_str()?.parse::<usize>().ok())
        .unwrap_or(0);
    let mut env = vec![
        (LOCALE_VAR.to_owned(), OsString::from("C")),
        (
            COUNT.to_owned(),
            (inherited + REPLAY_HOOK_CONFIG.len()).to_string().into(),
        ),
    ];
    for (index, &(key, value)) in (inherited..).zip(REPLAY_HOOK_CONFIG) {
        env.push((format!("GIT_CONFIG_KEY_{index}"), key.into()));
        env.push((format!("GIT_CONFIG_VALUE_{index}"), value.into()));
    }
    // Git reads its inherited command-line parameters after the numbered entries.
    if let Some(parameters) = git.inherited_var(cwd, PARAMETERS)? {
        let mut bytes = parameters.into_vec();
        for &(key, value) in REPLAY_HOOK_CONFIG {
            if !bytes.is_empty() {
                bytes.push(b' ');
            }
            bytes.extend_from_slice(format!("'{key}'='{value}'").as_bytes());
        }
        env.push((PARAMETERS.to_owned(), OsString::from_vec(bytes)));
    }
    let bindings: Vec<_> = env
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_os_str()))
        .collect();
    run(&bindings)
}

fn os_args(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}

fn one_id(argv: Vec<OsString>, stdout: &[u8]) -> Result<ObjectId, Error> {
    if let Some(ids) = ids_on_lines(stdout)
        && let [id] = ids.as_slice()
    {
        return Ok(id.clone());
    }
    Err(Error::GitBadOutput {
        argv,
        problem: format!("expected one object ID, got {}", stdout.escape_ascii()),
    })
}

fn require_success(argv: Vec<OsString>, output: Output) -> Result<Vec<u8>, Error> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(git_failed(argv, output))
    }
}

fn git_failed(argv: Vec<OsString>, output: Output) -> Error {
    Error::GitFailed {
        argv,
        status: output.status.code(),
        stderr: output.stderr,
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{self, Scratch, T0, commit_all, git_ok, write};
    use super::*;

    #[test]
    fn raw_replay_distinguishes_empty_messages_from_missing_separators() {
        let id = "1".repeat(40);
        let headers = format!(
            "commit {id}\ntree {id}\nauthor A <a@example.test> 1 +0000\ncommitter A <a@example.test> 1 +0000\n"
        );
        assert!(
            parse_replay_commit(headers.as_bytes())
                .unwrap()
                .subject
                .is_empty()
        );
        let signed = format!(
            "{headers}gpgsig -----BEGIN SSH SIGNATURE-----\n     signature content\n -----END SSH SIGNATURE-----\n"
        );
        assert!(
            parse_replay_commit(signed.as_bytes())
                .unwrap()
                .subject
                .is_empty()
        );
        let message = "    feat(09): retain this subject\n";
        let valid = format!("{headers}\n{message}");
        assert_eq!(
            parse_replay_commit(valid.as_bytes()).unwrap().subject,
            b"feat(09): retain this subject"
        );
        let malformed = format!("{headers}{message}");
        assert!(parse_replay_commit(malformed.as_bytes()).is_none());
    }

    #[test]
    fn detects_renames_and_copies_with_raw_paths() {
        assert_eq!(
            parse_path_moves(b"A\0added\0R090\0from\0to\nraw\0C100\0source\0copy\0"),
            Some(vec![
                PathMove {
                    from: b"from".to_vec(),
                    to: b"to\nraw".to_vec(),
                    action: "rename",
                },
                PathMove {
                    from: b"source".to_vec(),
                    to: b"copy".to_vec(),
                    action: "copy",
                },
            ])
        );
        assert!(parse_path_moves(b"R090\0from\0").is_none());
        assert!(parse_path_moves(b"C100\0source\0copy").is_none());
        assert!(parse_path_moves(b"X\0from\0").is_none());
    }

    fn fixture(name: &str) -> (Scratch, Repo, Git) {
        let scratch = Scratch::new(name).expect("scratch");
        git_ok(&scratch, &scratch.root, ["init", "-q"]).unwrap();
        write(&scratch.root.join("initial"), b"initial\n").unwrap();
        commit_all(&scratch, &scratch.root, "initial", T0).unwrap();
        let repo = Repo::discover(&scratch.root).unwrap();
        let git = Git::for_repo(scratch.env.clone(), &repo);
        (scratch, repo, git)
    }

    #[test]
    fn replay_can_retry_a_shared_rename_without_rename_detection() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (scratch, repo, git) = fixture("replay-rename-option");
        let cwd = &scratch.root;
        git_ok(&scratch, cwd, ["branch", "base"]).unwrap();
        write(&cwd.join("initial"), b"edited shared file\n").unwrap();
        commit_all(&scratch, cwd, "shared edit", T0).unwrap();
        let source = git_ok(&scratch, cwd, ["rev-parse", "HEAD"]).unwrap();
        let source = ObjectId::from_hex(source.trim_ascii()).unwrap();
        git_ok(&scratch, cwd, ["switch", "-q", "base"]).unwrap();
        git_ok(&scratch, cwd, ["mv", "initial", "renamed"]).unwrap();
        commit_all(&scratch, cwd, "shared rename", T0).unwrap();

        assert!(matches!(
            repo.cherry_pick(&git, cwd, &source, false).unwrap(),
            Pick::Picked
        ));
        assert_eq!(repo.staged_paths(&git, cwd).unwrap(), [b"renamed".to_vec()]);
        repo.reset_and_clean(&git, cwd).unwrap();
        assert!(matches!(
            repo.cherry_pick(&git, cwd, &source, true).unwrap(),
            Pick::Stopped { .. }
        ));
        assert_eq!(
            repo.unmerged_paths(&git, cwd).unwrap(),
            [b"initial".to_vec()]
        );
    }

    /// From the source parent to a base that renames `shared.txt` to
    /// `café.txt` and `other.txt` to `moved.txt`, and adds `copy.txt`, a
    /// near copy of `shared.txt`; returns the two commits.
    fn base_renames(name: &str) -> (Scratch, Repo, Git, ObjectId, ObjectId) {
        let (scratch, repo, git) = fixture(name);
        let cwd = &scratch.root;
        let shared = b"shared line one\nshared line two\nshared line three\n";
        write(&cwd.join("shared.txt"), shared).unwrap();
        write(
            &cwd.join("other.txt"),
            b"other line one\nother line two\nother line three\n",
        )
        .unwrap();
        commit_all(&scratch, cwd, "source parent", T0).unwrap();
        let from = git_ok(&scratch, cwd, ["rev-parse", "HEAD"]).unwrap();
        git_ok(&scratch, cwd, ["mv", "--", "shared.txt", "café.txt"]).unwrap();
        git_ok(&scratch, cwd, ["mv", "--", "other.txt", "moved.txt"]).unwrap();
        write(
            &cwd.join("copy.txt"),
            &[&shared[..], b"copied line\n"].concat(),
        )
        .unwrap();
        commit_all(&scratch, cwd, "base renames", T0).unwrap();
        let to = git_ok(&scratch, cwd, ["rev-parse", "HEAD"]).unwrap();
        let from = ObjectId::from_hex(from.trim_ascii()).unwrap();
        let to = ObjectId::from_hex(to.trim_ascii()).unwrap();
        (scratch, repo, git, from, to)
    }

    /// `café.txt` in UTF-8, as git writes it in `-z` output.
    const CAFE: &[u8] = &[0x63, 0x61, 0x66, 0xc3, 0xa9, 0x2e, 0x74, 0x78, 0x74];

    /// D-15, T-10-33: only the rename of a touched path explains its new
    /// name, compared as raw bytes; the rename of an untouched path and a
    /// copy explain nothing.
    #[test]
    fn renames_from_touched_paths_only() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (_scratch, repo, git, from, to) = base_renames("replay-renamed-touched");
        assert_eq!(
            repo.renamed_from_touched(&git, &from, &to, &[b"shared.txt".to_vec()])
                .unwrap(),
            [CAFE.to_vec()]
        );
        assert_eq!(
            repo.renamed_from_touched(&git, &from, &to, &[]).unwrap(),
            Vec::<Vec<u8>>::new()
        );
    }

    /// T-10-32: `diff.renames=false` in the repository's config, which the
    /// porcelain diff honours (the control), leaves the explicit `-M` read
    /// unchanged.
    #[test]
    fn renames_ignore_diff_renames_config() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (scratch, repo, git, from, to) = base_renames("replay-renames-config");
        let cwd = &scratch.root;
        let range = [from.to_string(), to.to_string()];
        // The porcelain's renames, read with the same `-z` parser.
        let has_rename = |output: &[u8]| {
            parse_path_moves(output)
                .unwrap()
                .iter()
                .any(|entry| entry.action == "rename")
        };
        let porcelain = |scratch: &Scratch| {
            git_ok(
                scratch,
                cwd,
                ["diff", "--name-status", "-z", &range[0], &range[1]],
            )
            .unwrap()
        };
        assert!(has_rename(&porcelain(&scratch)));
        git_ok(
            &scratch,
            cwd,
            ["config", "--local", "diff.renames", "false"],
        )
        .unwrap();
        assert!(!has_rename(&porcelain(&scratch)));
        assert_eq!(
            repo.renamed_from_touched(&git, &from, &to, &[b"shared.txt".to_vec()])
                .unwrap(),
            [CAFE.to_vec()]
        );
    }

    #[test]
    fn staged_paths_preserve_a_newline() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (scratch, repo, git) = fixture("replay-newline");
        write(&scratch.root.join("name\nwith-newline"), b"staged\n").unwrap();
        git_ok(&scratch, &scratch.root, ["add", "--", "name\nwith-newline"]).unwrap();
        assert_eq!(
            repo.staged_paths(&git, &scratch.root).unwrap(),
            vec![b"name\nwith-newline".to_vec()]
        );
    }

    #[test]
    fn unstaging_no_paths_does_not_spawn_git() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (scratch, repo, _) = fixture("replay-empty-paths");
        let git = Git::new(Vec::new());
        // A nonexistent working directory would make any child fail to spawn.
        repo.unstage_paths(&git, &scratch.root.join("absent"), &[])
            .unwrap();
    }

    #[test]
    fn index_matches_head_until_a_change_is_staged() {
        if testing::rerun_scrubbed() {
            return;
        }
        let (scratch, repo, git) = fixture("replay-index-head");
        assert!(repo.index_matches_head(&git, &scratch.root).unwrap());
        write(&scratch.root.join("initial"), b"modified\n").unwrap();
        assert!(repo.index_matches_head(&git, &scratch.root).unwrap());
        git_ok(&scratch, &scratch.root, ["add", "--", "initial"]).unwrap();
        assert!(!repo.index_matches_head(&git, &scratch.root).unwrap());
    }
}
