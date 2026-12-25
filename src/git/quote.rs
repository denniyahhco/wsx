//! Quoting bytes for output: `c_quote` for display, the one gix quoting call
//! wsx makes, and `shell_word` for an argument in a command wsx prints for
//! the user to run.

use gix::bstr::ByteSlice;

/// `raw` in git's C-style quoting, as git prints a path: printable ASCII
/// that needs no quoting comes back unchanged, and anything else is wrapped
/// in double quotes with control and non-ASCII bytes as escapes (`\033` for
/// ESC). Research measured it equal to `git ls-files` on every byte value.
pub fn c_quote(raw: &[u8]) -> Vec<u8> {
    gix::quote::ansi_c::quote(raw.as_bstr()).to_vec()
}

/// The raw bytes of `token`, a path as `c_quote` or git prints it: a token
/// that does not start with a double quote comes back unchanged, and one that
/// does must be exactly one C-quoted string, else `Err` with the reason.
///
/// Measured on git 2.56.0: on every byte value a file name can hold, this
/// reverses `git ls-files` output to the `git ls-files -z` name, with and
/// without `core.quotePath=false`. An octal escape above 377 is refused, as
/// git refuses it. gix stops at the closing quote and git accepts `"a"b` as
/// `a`, dropping the rest; here text after the closing quote is an error, so
/// a path cannot hide bytes behind its quoting. `\000` gives a NUL byte,
/// which no git path holds; the manifest refuses it, not this function.
pub fn c_unquote(token: &[u8]) -> Result<Vec<u8>, String> {
    let (raw, consumed) =
        gix::quote::ansi_c::undo(token.as_bstr()).map_err(|err| err.to_string())?;
    if consumed != token.len() {
        return Err("text after the closing quote".to_owned());
    }
    Ok(raw.to_vec())
}

/// Whether git would read `raw`, given to it as an argument, as an option:
/// it starts with `-`. No quoting changes that, since the shell hands git the
/// same bytes: a remote named `--upload-pack=<command>` in `git fetch` is an
/// option, quoted or not (D-36, issue #140). This is the one rule for every
/// command wsx prints: `shell_word` and `shell_path` have no form for such a
/// name, so a caller describes the fix in prose.
pub fn reads_as_option(raw: &[u8]) -> bool {
    raw.starts_with(b"-")
}

/// `raw` as one word that `sh`, `bash` and `fish` each read back as exactly
/// `raw`, for an argument in a command wsx prints for the user to paste, or
/// `None` when no such quoting exists here: for an empty value, for a name
/// git would read as an option (`reads_as_option`), and for any
/// byte outside printable ASCII (0x21 to 0x7e) or equal to `\`. A caller
/// prints a placeholder or prose instead, so that command must be edited
/// before it runs. Otherwise the bytes come back bare when each is an ASCII letter, a
/// digit, `/`, `.`, `_` or `-`, and single-quoted, each `'` written `'\''`,
/// when any is not.
///
/// `c_quote` is display quoting and leaves `$`, `(` and backquote alone, so a
/// command line built from it runs a command substitution held in a ref
/// name: `git check-ref-format` accepts `refs/replace/$(touch${IFS}m)`.
/// Measured on git 2.56.0: with that name single-quoted, `sh -c`, `bash -c`
/// and `fish -c` each removed the ref with exit 0 and ran nothing, and
/// `'\''` removed `refs/replace/it's` in all three; with the name bare, `sh`
/// and `bash` ran the substitution and `git update-ref` exited 1 with the
/// ref still present. dash, the pinned image's `/bin/sh`, gave the same two
/// results. Backslash is excluded because fish reads `\\` and `\'` inside
/// single quotes and sh does not.
pub fn shell_word(raw: &[u8]) -> Option<String> {
    if reads_as_option(raw) {
        return None;
    }
    single_quoted(raw, false)
}

/// A worktree path as one word that `sh` and `bash` each read back as exactly
/// `raw`, for a `cd` or `git -C` operand in a command wsx prints, or `None`:
/// `shell_word`'s rule with the space byte (0x20) also accepted, so an empty
/// value, one that starts with `-`, a control byte, a non-ASCII byte or `\` has no form, and any byte
/// outside the bare set (a space included) single-quotes the whole word.
///
/// A path needs the space: a directory such as `/home/me/My Projects/ws` is
/// ordinary, and without it the command would never be printed. A ref name
/// never holds one (`git check-ref-format` refuses it), so `shell_word` keeps
/// refusing 0x20 rather than accept a byte it has no use for. Measured on git
/// 2.56.1 hosts: `cd '<dir>/My Projects/it'\''s' && pwd` under `/bin/sh`,
/// `bash` and `fish` each printed that directory
/// (`shell_path_is_read_back_by_sh_and_bash` repeats it for sh and bash).
pub fn shell_path(raw: &[u8]) -> Option<String> {
    if reads_as_option(raw) {
        return None;
    }
    single_quoted(raw, true)
}

/// A name for a sentence, never for a command: `shell_word`'s quoting where
/// it exists, kept for a name that starts with `-` too, else `c_quote`. A
/// sentence is not safe to paste: `c_quote` leaves shell syntax such as
/// `$(...)` live (#143), and the word may be one git reads as an option. So
/// a command takes its
/// argument from `shell_word` and is left out when that gives `None`: no
/// caller falls back from `shell_word` to this or to the raw name
/// (`no_caller_falls_back_from_a_shell_word`, #140).
pub fn prose_word(raw: &[u8]) -> String {
    single_quoted(raw, false).unwrap_or_else(|| String::from_utf8_lossy(&c_quote(raw)).into_owned())
}

/// `prose_word` for a path: the space byte is quoted as `shell_path` does.
pub fn prose_path(raw: &[u8]) -> String {
    single_quoted(raw, true).unwrap_or_else(|| String::from_utf8_lossy(&c_quote(raw)).into_owned())
}

/// `raw` bare or single-quoted by `shell_word`'s rule, the space byte also
/// accepted with `space`, whatever its first byte is.
fn single_quoted(raw: &[u8], space: bool) -> Option<String> {
    let low = if space { 0x20 } else { 0x21 };
    let accepted = |byte: &u8| (low..=0x7e).contains(byte) && *byte != b'\\';
    if raw.is_empty() || !raw.iter().all(accepted) {
        return None;
    }
    // Printable ASCII and the space are valid UTF-8, so nothing is lost.
    let text = String::from_utf8_lossy(raw);
    let bare = |byte: &u8| byte.is_ascii_alphanumeric() || b"/._-".contains(byte);
    if raw.iter().all(bare) {
        Some(text.into_owned())
    } else {
        Some(format!("'{}'", text.replace('\'', r"'\''")))
    }
}

/// A name for the properties of printed output (#140): it may start with
/// `-`, holds any printable ASCII, shell syntax included, and its `zq` and
/// `qz` ends keep it from matching a word of the message by chance.
///
/// `unsafe_command_word` gives the first word in `text` that puts `name` in a
/// command unsafely. A command is a tab-indented line, or in a
/// sentence a program and a subcommand that takes a name (`git merge`,
/// `wsx rm`, `cd`; not `wsx sync`, which takes none and opens sentences such
/// as "wsx sync last merged into") with the words after them up to the end
/// of the clause. A word that holds
/// `name` there must not start with `-`, quoted or not, and when `name`
/// needs quoting the word must be single-quoted and hold it as `shell_word`
/// writes it.
#[cfg(test)]
pub const MARKED_NAME: &str = "-?zq[\\x21-\\x7e]{0,10}qz";

/// The rule `MARKED_NAME` describes.
#[cfg(test)]
pub fn unsafe_command_word(text: &str, name: &[u8]) -> Option<String> {
    const VERBS: [&str; 25] = [
        "merge",
        "fetch",
        "switch",
        "remote",
        "update-ref",
        "reflog",
        "config",
        "worktree",
        "symbolic-ref",
        "branch",
        "checkout",
        "-C",
        "push",
        "pull",
        "rebase",
        "show",
        "log",
        "reset",
        "revert",
        "new",
        "rm",
        "land",
        "cut",
        "init",
        "update",
    ];
    let name = String::from_utf8_lossy(name).into_owned();
    let bare = |byte: u8| byte.is_ascii_alphanumeric() || b"/._-".contains(&byte);
    let needs_quotes = !name.bytes().all(bare);
    let escaped = name.replace('\'', r"'\''");
    let bad = |word: &str| {
        if !word.contains(&name) {
            return false;
        }
        let inner = word.trim_start_matches('(');
        let option = inner.trim_start_matches('\'').starts_with('-');
        option || (needs_quotes && !(inner.starts_with('\'') && inner.contains(&escaped)))
    };
    for line in text.lines() {
        let words: Vec<&str> = line.split(' ').collect();
        if line.starts_with('\t') {
            if let Some(word) = words.iter().find(|word| bad(word)) {
                return Some((*word).to_owned());
            }
            continue;
        }
        for (at, word) in words.iter().enumerate() {
            let program = word.trim_start_matches('(');
            let verb = words.get(at + 1).copied().unwrap_or_default();
            let starts = match program {
                "cd" | "rmdir" => at + 1,
                "git" | "wsx" if VERBS.contains(&verb) => at + 2,
                _ => continue,
            };
            for word in &words[starts.min(words.len())..] {
                if bad(word) {
                    return Some((*word).to_owned());
                }
                if word.ends_with([',', ';', '.', ':', ')']) {
                    break;
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::Output;

    use gix::bstr::ByteSlice;
    use proptest::prelude::Strategy as _;

    use super::super::Error;
    use super::super::testing::{
        self, Scratch, T0, all_bytes_repo, commit_all, git_ok, records, write,
    };
    use super::{c_quote, c_unquote, shell_path, shell_word};

    /// A ref name `git check-ref-format` accepts that holds a command
    /// substitution creating the file `marker` in the shell's directory.
    const SHELL_SYNTAX_REF: &str = "refs/replace/$(touch${IFS}marker)";

    /// `<root>/<name>` with `a.txt` committed on `main` and the ref
    /// `SHELL_SYNTAX_REF` at `HEAD`, set by git with the name as one
    /// argument; canonical.
    fn repo_with_shell_syntax_ref(scratch: &Scratch, name: &str) -> PathBuf {
        let dir = scratch.root.join(name);
        std::fs::create_dir_all(&dir)
            .unwrap_or_else(|err| panic!("create {}: {err}", dir.display()));
        let ok = |args: &[&str]| git_ok(scratch, &dir, args).unwrap_or_else(|err| panic!("{err}"));
        ok(&["init", "-q", "-b", "main"]);
        write(&dir.join("a.txt"), b"a\n").expect("write a.txt");
        commit_all(scratch, &dir, "first", T0).expect("commit");
        ok(&["update-ref", SHELL_SYNTAX_REF, "HEAD"]);
        assert!(
            ref_exists(scratch, &dir),
            "git update-ref did not create {SHELL_SYNTAX_REF}"
        );
        dir.canonicalize()
            .unwrap_or_else(|err| panic!("canonicalize {}: {err}", dir.display()))
    }

    /// Whether `git show-ref --verify --quiet SHELL_SYNTAX_REF` finds the ref
    /// in `dir`.
    fn ref_exists(scratch: &Scratch, dir: &Path) -> bool {
        let output = testing::git(
            scratch,
            dir,
            ["show-ref", "--verify", "--quiet", SHELL_SYNTAX_REF],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        match output.status.code() {
            Some(0) => true,
            Some(1) => false,
            other => panic!(
                "git show-ref --verify --quiet {SHELL_SYNTAX_REF} exited {other:?}: {}",
                String::from_utf8_lossy(&output.stderr).trim_end()
            ),
        }
    }

    /// Runs `line` as `/bin/sh -c <line>` in `dir` with the scratch
    /// environment and stdin from `/dev/null`.
    fn run_pasted(scratch: &Scratch, dir: &Path, line: &str) -> Output {
        testing::command("/bin/sh", dir, &scratch.env)
            .arg("-c")
            .arg(line)
            .output()
            .unwrap_or_else(|err| panic!("run /bin/sh -c {line:?}: {err}"))
    }

    #[test]
    fn shell_word_quotes_what_a_shell_would_read() {
        let rows: [(&[u8], &str); 7] = [
            (b"origin", "origin"),
            (b"a/b", "a/b"),
            (
                b"refs/remotes/origin/develop",
                "refs/remotes/origin/develop",
            ),
            (
                b"refs/replace/$(touch${IFS}m)",
                "'refs/replace/$(touch${IFS}m)'",
            ),
            (b"it's", r"'it'\''s'"),
            (b"a;b", "'a;b'"),
            (b"a|b", "'a|b'"),
        ];
        for (raw, word) in rows {
            assert_eq!(
                shell_word(raw).as_deref(),
                Some(word),
                "shell_word({:?})",
                String::from_utf8_lossy(raw)
            );
        }
    }

    #[test]
    fn shell_word_has_no_form_for_bytes_a_quote_cannot_carry() {
        let rows: [&[u8]; 5] = [b"", b" ", b"\\", b"\x1b", b"\xe9"];
        for raw in rows {
            assert_eq!(shell_word(raw), None, "shell_word({raw:?})");
        }
    }

    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config {
            cases: 4096,
            failure_persistence: None,
            ..proptest::test_runner::Config::default()
        })]

        /// D-36 (#140): no word either function gives starts with `-`, bare
        /// or inside its quotes, so no command built from one hands git a
        /// name it would read as an option. Every other name keeps the form
        /// it had: only a leading `-` takes the form away.
        #[test]
        fn no_shell_word_reads_as_an_option(
            raw in proptest::prop_oneof![
                "-[\\x21-\\x7e]{0,12}".prop_map(String::into_bytes),
                "[\\x20-\\x7e]{1,12}".prop_map(String::into_bytes),
                proptest::collection::vec(proptest::prelude::any::<u8>(), 0..12),
            ]
        ) {
            let printable = |byte: &u8| (0x20..=0x7e).contains(byte) && *byte != b'\\';
            let carried = !raw.is_empty() && raw.iter().all(printable);
            let dashed = raw.first() == Some(&b'-');
            for (word, spaced) in [(shell_word(&raw), false), (shell_path(&raw), true)] {
                let expected = carried && !dashed && (spaced || !raw.contains(&b' '));
                proptest::prop_assert_eq!(word.is_some(), expected, "{:?}", raw);
                if let Some(word) = word {
                    let inner = word.strip_prefix('\'').unwrap_or(&word);
                    proptest::prop_assert!(!inner.starts_with('-'), "{}", word);
                }
            }
        }
    }

    /// D-36 (#140): a name that starts with `-` has no form, quoted or not,
    /// since quoting does not stop git from reading it as an option. A `-`
    /// elsewhere changes nothing.
    #[test]
    fn a_name_git_reads_as_an_option_has_no_form() {
        let rows: [&[u8]; 5] = [b"-x", b"--upload-pack=x", b"-", b"-a;b", b"--"];
        for raw in rows {
            assert_eq!(shell_word(raw), None, "shell_word({raw:?})");
            assert_eq!(shell_path(raw), None, "shell_path({raw:?})");
        }
        assert_eq!(shell_word(b"a-b").as_deref(), Some("a-b"));
        assert_eq!(shell_word(b"a;-b").as_deref(), Some("'a;-b'"));
        assert_eq!(shell_path(b"/a/-b").as_deref(), Some("/a/-b"));
    }

    #[test]
    fn shell_path_quotes_a_space() {
        let spaced: &[u8] = b"/home/me/My Projects/ws";
        assert_eq!(
            shell_path(spaced).as_deref(),
            Some("'/home/me/My Projects/ws'")
        );
        assert_eq!(shell_path(b"/a/b").as_deref(), Some("/a/b"));
        assert_eq!(shell_word(spaced), None, "shell_word accepts a space");
    }

    #[test]
    fn shell_path_has_no_form_for_control_or_non_ascii_bytes() {
        let rows: [&[u8]; 6] = [
            b"",
            b"/a\tb",
            b"/a\nb",
            b"/a\x7fb",
            b"/a\xc3\xa9b",
            b"/a\\b",
        ];
        for raw in rows {
            assert_eq!(shell_path(raw), None, "shell_path({raw:?})");
        }
    }

    #[test]
    fn shell_path_is_read_back_by_sh_and_bash() {
        let scratch = Scratch::new("shell-path-read-back").expect("create scratch");
        let dir = scratch.root.join("My Projects/it's");
        std::fs::create_dir_all(&dir)
            .unwrap_or_else(|err| panic!("create {}: {err}", dir.display()));
        let word = shell_path(dir.as_os_str().as_encoded_bytes())
            .unwrap_or_else(|| panic!("shell_path({}) has no form", dir.display()));
        let line = format!("cd {word} && pwd");
        for shell in ["/bin/sh", "bash"] {
            let output = testing::command(shell, &scratch.root, &scratch.env)
                .arg("-c")
                .arg(&line)
                .output()
                .unwrap_or_else(|err| panic!("run {shell} -c {line:?}: {err}"));
            assert_eq!(
                output.stdout,
                [dir.as_os_str().as_encoded_bytes(), b"\n"].concat(),
                "{shell} -c {line:?}: {}",
                String::from_utf8_lossy(&output.stderr).trim_end()
            );
        }
    }

    #[test]
    fn pasted_command_removes_a_ref_named_with_shell_syntax() {
        let scratch = Scratch::new("shell-word-paste").expect("create scratch");
        let dir = repo_with_shell_syntax_ref(&scratch, "repo");
        let word = shell_word(SHELL_SYNTAX_REF.as_bytes())
            .unwrap_or_else(|| panic!("shell_word({SHELL_SYNTAX_REF}) has no form"));
        let line = format!("git update-ref --no-deref -d {word}");
        let output = run_pasted(&scratch, &dir, &line);
        assert_eq!(
            output.status.code(),
            Some(0),
            "/bin/sh -c {line:?}: {}",
            String::from_utf8_lossy(&output.stderr).trim_end()
        );
        assert!(
            !dir.join("marker").exists(),
            "/bin/sh -c {line:?} ran the command substitution"
        );
        assert!(
            !ref_exists(&scratch, &dir),
            "/bin/sh -c {line:?} left {SHELL_SYNTAX_REF}"
        );
    }

    #[test]
    fn display_quoting_leaves_a_command_substitution_live() {
        let scratch = Scratch::new("c-quote-paste").expect("create scratch");
        let dir = repo_with_shell_syntax_ref(&scratch, "repo");
        let shown = String::from_utf8(c_quote(SHELL_SYNTAX_REF.as_bytes()))
            .expect("c_quote of ASCII is ASCII");
        let line = format!("git update-ref --no-deref -d {shown}");
        let output = run_pasted(&scratch, &dir, &line);
        assert_ne!(
            output.status.code(),
            Some(0),
            "/bin/sh -c {line:?} succeeded"
        );
        assert!(
            dir.join("marker").exists(),
            "/bin/sh -c {line:?} did not run the command substitution"
        );
        assert!(
            ref_exists(&scratch, &dir),
            "/bin/sh -c {line:?} removed {SHELL_SYNTAX_REF}"
        );
    }

    /// `<root>/$(touch marker)`: a repository path holding a command
    /// substitution that creates `marker` in the shell's directory.
    fn shell_syntax_path(scratch: &Scratch) -> PathBuf {
        scratch.root.join("$(touch marker)")
    }

    /// What `git config --global --get-all safe.directory` prints in the
    /// scratch environment.
    fn global_safe_directories(scratch: &Scratch) -> String {
        let output = testing::git(
            scratch,
            &scratch.root,
            ["config", "--global", "--get-all", "safe.directory"],
        )
        .unwrap_or_else(|err| panic!("{err}"));
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    #[test]
    fn foreign_owner_fix_does_not_run_a_substitution() {
        let scratch = Scratch::new("foreign-owner-paste").expect("create scratch");
        let path = shell_syntax_path(&scratch);
        let message = Error::ForeignOwner { path: path.clone() }.to_string();
        let mut lines = message.lines();
        lines
            .find(|line| *line == "To trust it, run:")
            .unwrap_or_else(|| panic!("no fix line in {message:?}"));
        let line = lines
            .next()
            .and_then(|line| line.strip_prefix('\t'))
            .unwrap_or_else(|| panic!("no tab-indented command in {message:?}"));
        let output = run_pasted(&scratch, &scratch.root, line);
        assert!(
            !scratch.root.join("marker").exists(),
            "/bin/sh -c {line:?} ran the command substitution"
        );
        assert_eq!(
            output.status.code(),
            Some(0),
            "/bin/sh -c {line:?}: {}",
            String::from_utf8_lossy(&output.stderr).trim_end()
        );
        assert_eq!(
            global_safe_directories(&scratch),
            format!("{}\n", path.display()),
            "/bin/sh -c {line:?} did not trust the exact path"
        );
    }

    #[test]
    fn unquoted_foreign_owner_fix_runs_a_substitution() {
        let scratch = Scratch::new("foreign-owner-paste-unquoted").expect("create scratch");
        let path = shell_syntax_path(&scratch);
        let line = format!(
            "git config --global --add safe.directory {}",
            path.display()
        );
        run_pasted(&scratch, &scratch.root, &line);
        assert!(
            scratch.root.join("marker").exists(),
            "/bin/sh -c {line:?} did not run the command substitution"
        );
    }

    /// The raw names `git ls-files -z` lists in `repo`, and the lines
    /// `git <config> ls-files` prints there, both in index order, so the two
    /// lists pair up by position.
    fn listing(scratch: &Scratch, repo: &Path, config: &[&str]) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
        let ls = |args: &[&str]| git_ok(scratch, repo, args).unwrap_or_else(|err| panic!("{err}"));
        let raw = records(&ls(&["ls-files", "-z"]), 0);
        let lines = records(&ls(&[config, &["ls-files"]].concat()), b'\n');
        assert_eq!(
            raw.len(),
            lines.len(),
            "git {config:?} ls-files and git ls-files -z list different counts"
        );
        (raw, lines)
    }

    /// Each position where `ours` and `git` differ, both shown escaped.
    fn differences(ours: &[Vec<u8>], git: &[Vec<u8>]) -> Vec<String> {
        assert_eq!(ours.len(), git.len(), "the lists differ in length");
        ours.iter()
            .zip(git)
            .enumerate()
            .filter(|(_, (left, right))| left != right)
            .map(|(index, (left, right))| {
                format!(
                    "{index}: ours {:?}, git {:?}",
                    left.as_bstr(),
                    right.as_bstr()
                )
            })
            .collect()
    }

    /// How many positions of `ours` and `git` differ, with the first five,
    /// or `None` when the lists are equal.
    fn mismatch_report(ours: &[Vec<u8>], git: &[Vec<u8>]) -> Option<String> {
        const SHOWN: usize = 5;
        let found = differences(ours, git);
        (!found.is_empty()).then(|| {
            format!(
                "{} of {} differ, first {:?}",
                found.len(),
                ours.len(),
                &found[..found.len().min(SHOWN)]
            )
        })
    }

    #[test]
    fn c_quote_matches_git_on_every_byte() {
        let scratch = Scratch::new("quote-all-bytes").expect("create scratch");
        let repo = all_bytes_repo(&scratch).unwrap_or_else(|err| panic!("{err}"));
        let (raw, lines) = listing(&scratch, &repo, &[]);
        let ours: Vec<Vec<u8>> = raw.iter().map(|name| c_quote(name)).collect();
        if let Some(report) = mismatch_report(&ours, &lines) {
            panic!("c_quote differs from git ls-files: {report}");
        }
    }

    #[test]
    fn a_changed_byte_is_detected() {
        let scratch = Scratch::new("quote-changed-byte").expect("create scratch");
        let repo = all_bytes_repo(&scratch).unwrap_or_else(|err| panic!("{err}"));
        let (mut raw, lines) = listing(&scratch, &repo, &[]);
        let changed = raw
            .iter()
            .position(|name| name == b"p\x01q")
            .expect("git ls-files -z lists p<01>q");
        raw[changed][1] = 0x02;
        let ours: Vec<Vec<u8>> = raw.iter().map(|name| c_quote(name)).collect();
        assert_eq!(
            differences(&ours, &lines).len(),
            1,
            "one changed byte did not make exactly one quoted line differ"
        );
    }

    #[test]
    fn c_unquote_reverses_git_output_on_every_byte() {
        let scratch = Scratch::new("unquote-all-bytes").expect("create scratch");
        let repo = all_bytes_repo(&scratch).unwrap_or_else(|err| panic!("{err}"));
        let (raw, quoted) = listing(&scratch, &repo, &[]);
        let (raw_again, unquoted_path) = listing(&scratch, &repo, &["-c", "core.quotePath=false"]);
        assert_eq!(raw, raw_again, "git ls-files -z changed between runs");
        assert_ne!(
            quoted, unquoted_path,
            "core.quotePath=false printed the same lines as the default"
        );
        for (config, lines) in [
            ("default", &quoted),
            ("core.quotePath=false", &unquoted_path),
        ] {
            let ours: Vec<Vec<u8>> = lines
                .iter()
                .map(|line| {
                    c_unquote(line)
                        .unwrap_or_else(|err| panic!("c_unquote({:?}): {err}", line.as_bstr()))
                })
                .collect();
            if let Some(report) = mismatch_report(&ours, &raw) {
                panic!(
                    "c_unquote of git ls-files ({config}) differs from git ls-files -z: {report}"
                );
            }
        }
    }

    #[test]
    fn octal_escape_at_the_byte_limit_parses() {
        assert_eq!(c_unquote(br#""\377""#), Ok(vec![0xff]));
    }

    #[test]
    fn octal_escape_past_the_byte_limit_is_refused() {
        let result = c_unquote(br#""\400""#);
        assert!(
            result.is_err(),
            "c_unquote of an escape past 377: {result:?}"
        );
    }

    #[test]
    fn c_unquote_refuses_text_after_the_closing_quote() {
        assert_eq!(
            c_unquote(br#""a"b"#),
            Err("text after the closing quote".to_owned())
        );
    }

    #[test]
    fn c_unquote_refuses_an_unterminated_token() {
        let result = c_unquote(br#""abc"#);
        assert!(
            result.is_err(),
            "c_unquote of an unterminated token: {result:?}"
        );
    }

    #[test]
    fn c_unquote_refuses_an_unknown_escape() {
        let result = c_unquote(br#""a\q""#);
        assert!(
            result.is_err(),
            "c_unquote of an unknown escape: {result:?}"
        );
    }

    /// The files under `dir`, recursively.
    fn rust_files(dir: &Path, into: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("read the source directory") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                rust_files(&path, into);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                into.push(path);
            }
        }
    }

    /// The places in `source` where a `shell_word` or `shell_path` call is
    /// followed, in the same statement, by an `unwrap_or` fallback.
    fn fallbacks(source: &str) -> Vec<usize> {
        let mut found = Vec::new();
        for call in ["shell_word(", "shell_path("] {
            for (at, _) in source.match_indices(call) {
                let rest = &source[at..];
                let end = rest.find([';', '{']).unwrap_or(rest.len());
                if rest[..end].contains("unwrap_or") {
                    found.push(source[..at].lines().count());
                }
            }
        }
        found
    }

    /// #140: no caller in `src` falls back from `shell_word` or `shell_path`
    /// to another form of the name: a `None` there means "print no command",
    /// and an `unwrap_or` after it is how `wsx init` came to print
    /// `git merge` with a raw name. The model's `command_word` and the
    /// git error for a missing remote object fall back to a fixed
    /// placeholder, which is not the name. Control: the shape the regression
    /// had is found.
    #[test]
    fn no_caller_falls_back_from_a_shell_word() {
        const PLACEHOLDERS: [&str; 2] = [
            "git::shell_word(bytes).unwrap_or_else(|| placeholder.to_owned())",
            ".and_then(shell_word)",
        ];
        let regression = "fn shown_name(raw: &[u8]) -> String {\n    shell_word(raw).unwrap_or_else(|| String::from_utf8_lossy(&git::c_quote(raw)).into_owned())\n}\n";
        assert_eq!(fallbacks(regression), vec![2]);
        let mut files = Vec::new();
        rust_files(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        assert!(files.len() > 20, "{} files", files.len());
        let mut found = Vec::new();
        for file in files {
            // This file's tests name the shape and unwrap a form to panic.
            if file.ends_with("git/quote.rs") {
                continue;
            }
            let source = std::fs::read_to_string(&file).expect("read a source file");
            let source = PLACEHOLDERS
                .iter()
                .fold(source, |source, allowed| source.replace(allowed, ""));
            for line in fallbacks(&source) {
                found.push(format!("{}:{line}", file.display()));
            }
        }
        assert!(found.is_empty(), "a fallback from a shell word: {found:?}");
    }

    /// `unsafe_command_word` judges printed text as the output properties
    /// need: a quoted name in a command passes, a bare name with shell syntax,
    /// a name unquoted in a sentence's command and a word that starts with
    /// `-`, quoted or not, are each found, and a name in the sentence around
    /// a command is not.
    #[test]
    fn unsafe_command_words_are_found() {
        let name = b"x;touch${IFS}m";
        let dashed = b"-x;touch${IFS}m";
        let found = |text: &str, name: &[u8]| super::unsafe_command_word(text, name);
        assert_eq!(found("\tgit merge 'x;touch${IFS}m/develop'", name), None);
        assert_eq!(
            found("merge it (git merge 'x;touch${IFS}m/develop'), then", name),
            None
        );
        assert_eq!(
            found("x;touch${IFS}m is not merged; merge it by hand.", name),
            None
        );
        assert_eq!(
            found(
                "wsx sync's record x;touch${IFS}m, then run wsx sync again.",
                name
            ),
            None
        );
        assert_eq!(found("\tgit update-ref refs/wsx/-x", b"-x"), None);
        assert!(found("\tgit merge x;touch${IFS}m/develop", name).is_some());
        assert!(found("merge it (git merge x;touch${IFS}m/develop), then", name).is_some());
        assert!(
            found(
                "to proceed: git merge -x;touch${IFS}m/develop, then",
                dashed
            )
            .is_some()
        );
        assert!(found("\tgit merge '-x;touch${IFS}m/develop'", dashed).is_some());
        assert!(found("\tgit fetch -x", b"-x").is_some());
        assert!(found("\tcd -x && wsx sync", b"-x").is_some());
    }
}
