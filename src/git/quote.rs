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
    let (raw, consumed) = c_unquote_start(token)?;
    if consumed != token.len() {
        return Err("text after the closing quote".to_owned());
    }
    Ok(raw)
}

/// `c_unquote` for the quoted string `text` starts with, and how many bytes
/// it takes there, quotes included.
pub(super) fn c_unquote_start(text: &[u8]) -> Result<(Vec<u8>, usize), String> {
    let (raw, consumed) =
        gix::quote::ansi_c::undo(text.as_bstr()).map_err(|err| err.to_string())?;
    Ok((raw.to_vec(), consumed))
}

/// One argument of a command wsx prints for the user to paste: the only
/// thing a name is put into a command with. Its values are what
/// `shell_word` and `shell_path` give and a `<placeholder>`
/// (`ShellWord::placeholder`); it has no constructor from a string and gives
/// none back but through `Display`, so a caller that has no word cannot fall
/// back to another form of the name where one is expected: `wsx init` came
/// to print `git merge` with a raw name through such a fallback (#140).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShellWord(String);

impl ShellWord {
    /// `name`, which is `<`, lower-case words and `>`, standing for a value
    /// the reader fills in before the command runs: pasted as it is, a shell
    /// reads it as redirections and the command fails (#143). Anything else
    /// panics: this is no way to put a name in a command.
    pub fn placeholder(name: &'static str) -> ShellWord {
        let inner = name
            .strip_prefix('<')
            .and_then(|rest| rest.strip_suffix('>'));
        let plain = |inner: &str| {
            !inner.is_empty()
                && inner
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte == b' ')
        };
        assert!(inner.is_some_and(plain), "{name:?} is no placeholder");
        ShellWord(name.to_owned())
    }
}

impl std::fmt::Display for ShellWord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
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
pub fn shell_word(raw: &[u8]) -> Option<ShellWord> {
    if reads_as_option(raw) {
        return None;
    }
    single_quoted(raw, false).map(ShellWord)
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
pub fn shell_path(raw: &[u8]) -> Option<ShellWord> {
    if reads_as_option(raw) {
        return None;
    }
    single_quoted(raw, true).map(ShellWord)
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

/// `text` with its controls and its invisible format characters escaped (`\t`,
/// `\u{1b}`, `\u{202e}`) and its line breaks kept, so multi-line output stays
/// readable, no control reaches the terminal and what is shown is in the order
/// it is written in.
pub fn safe_diagnostic(text: &str) -> String {
    escaped(text, false)
}

/// Text wsx did not write (git's stderr, a gix or system error), for a message:
/// `safe_diagnostic`, with white space that starts a line escaped too
/// (`\t`, `\u{20}`). An indented line is a command wsx wrote, by a tab or,
/// in doctor's report, by spaces, so no relayed line may look like one (#143).
pub fn relayed(text: &str) -> String {
    escaped(text, true)
}

/// Whether `ch` changes how the text around it is shown, or is not shown at
/// all, without being a control: the bidirectional marks, embeddings,
/// overrides and isolates, which can make a line read as another one, and
/// the other invisible format characters and line separators (ER-14). It is
/// every character of the categories Cf, Zl and Zp in Unicode 17, with the
/// unassigned ones between them in two blocks set aside for such characters.
fn is_format(ch: char) -> bool {
    matches!(ch,
        '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}' | '\u{6dd}' | '\u{70f}'
        | '\u{890}'..='\u{891}' | '\u{8e2}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
        | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}' | '\u{1bca0}'..='\u{1bca3}'
        | '\u{1d173}'..='\u{1d17a}' | '\u{e0000}'..='\u{e007f}')
}

/// `text` with its controls and format characters escaped but the line breaks, and with `indent`
/// the first character of a line when it is white space.
fn escaped(text: &str, indent: bool) -> String {
    let mut safe = String::new();
    let mut line_start = true;
    for ch in text.chars() {
        if ch == '\n' {
            safe.push(ch);
        } else if ch.is_control() || is_format(ch) {
            safe.extend(ch.escape_default());
        } else if indent && line_start && ch.is_whitespace() {
            safe.extend(ch.escape_unicode());
        } else {
            safe.push(ch);
        }
        line_start = ch == '\n';
    }
    safe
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
/// `name` there, as it is or in display quoting (`c_quote`), must not start
/// with `-`, quoted or not; when `name` needs quoting the word must be
/// single-quoted and hold it as `shell_word` writes it; and a name with a
/// backslash, which has no shell word, must not be there at all.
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
    // The name as a sentence shows it when no shell word carries it: a
    // command must not hold that form either (D-41).
    // Without its two quotes, since a longer word can hold it
    // (`"<name>/develop"`).
    let display = String::from_utf8_lossy(&c_quote(name)).into_owned();
    let display = display.trim_matches('"').to_owned();
    let name = String::from_utf8_lossy(name).into_owned();
    let bare = |byte: u8| byte.is_ascii_alphanumeric() || b"/._-".contains(&byte);
    let needs_quotes = !name.bytes().all(bare);
    // No quoting carries a backslash to sh and fish alike.
    let no_form = name.contains('\\');
    let escaped = name.replace('\'', r"'\''");
    let bad = |word: &str| {
        if !word.contains(&name) && !word.contains(&display) {
            return false;
        }
        let inner = word.trim_start_matches('(');
        let option = inner.trim_start_matches(['\'', '"']).starts_with('-');
        let quoted = inner.starts_with('\'') && inner.contains(&escaped);
        option || no_form || (needs_quotes && !quoted)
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
    use super::{c_quote, c_unquote, relayed, safe_diagnostic, shell_path, shell_word};

    /// #143: a tab is escaped wherever it stands, in the middle of a line too,
    /// line breaks stay, and `relayed` also escapes the space a line starts
    /// with, which would read as the indent of doctor's commands.
    #[test]
    fn a_tab_is_escaped_anywhere_and_line_breaks_stay() {
        let text = "a\tb\n\tc\x1b\n  d e\n";
        assert_eq!(safe_diagnostic(text), "a\\tb\n\\tc\\u{1b}\n  d e\n");
        assert_eq!(relayed(text), "a\\tb\n\\tc\\u{1b}\n\\u{20} d e\n");
    }

    /// ER-14: each character that reorders or hides text without being a
    /// control is escaped, and visible text of any script stays.
    #[test]
    fn format_characters_are_escaped() {
        let hidden = "\u{ad}\u{61c}\u{200b}\u{200e}\u{200f}\u{2028}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\
                      \u{2060}\u{2066}\u{2067}\u{2068}\u{2069}\u{feff}\u{e0041}\
                      \u{600}\u{605}\u{6dd}\u{70f}\u{890}\u{891}\u{8e2}\u{180e}\u{2064}\u{206f}\
                      \u{fff9}\u{fffb}\u{110bd}\u{110cd}\u{13430}\u{1343f}\u{1bca0}\u{1bca3}\
                      \u{1d173}\u{1d17a}\u{e0001}\u{e0020}\u{e007f}";
        for ch in hidden.chars() {
            let shown = format!("a{}b", ch.escape_unicode());
            assert_eq!(safe_diagnostic(&format!("a{ch}b")), shown);
            assert_eq!(relayed(&format!("a{ch}b")), shown);
        }
        let visible = "caf\u{e9} \u{5e9}\u{5dc} \u{627} \u{65e5}\u{672c} \u{1f600}";
        assert_eq!(safe_diagnostic(visible), visible);
    }

    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config {
            cases: 512,
            failure_persistence: None,
            ..proptest::test_runner::Config::default()
        })]

        /// ER-13, ER-14: whatever is relayed, no control but the line break and
        /// no format character is left, the visible characters are all there,
        /// and escaping text that is escaped already changes nothing, so an
        /// error's message may go through either escape again.
        #[test]
        fn escaped_text_is_inert_and_stays_as_it_is(
            pieces in proptest::collection::vec(
                proptest::prop_oneof![
                    ("[ -~\\p{L}\n]", proptest::strategy::Just(false)),
                    ("[\\p{Cc}--\n]", proptest::strategy::Just(true)),
                    // The table of proptest's regex engine, not `is_format`'s own.
                    ("[\\p{Cf}\\p{Zl}\\p{Zp}]", proptest::strategy::Just(true)),
                ],
                0..24,
            )
        ) {
            let text: String = pieces.iter().map(|(piece, _)| piece.as_str()).collect();
            for escape in [safe_diagnostic, relayed] {
                let shown = escape(&text);
                for (hidden, _) in pieces.iter().filter(|(_, hidden)| *hidden) {
                    proptest::prop_assert!(!shown.contains(hidden), "{:?} in {:?}", hidden, shown);
                }
                for ch in text.chars().filter(|ch| ch.is_alphanumeric()) {
                    proptest::prop_assert!(shown.contains(ch), "{:?} in {:?}", ch, shown);
                }
                proptest::prop_assert_eq!(&safe_diagnostic(&shown), &shown);
                proptest::prop_assert_eq!(&escape(&shown), &shown);
            }
        }
    }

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
                shell_word(raw).map(|word| word.to_string()).as_deref(),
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
                    let word = word.to_string();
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
        assert_eq!(
            shell_word(b"a-b").map(|word| word.to_string()).as_deref(),
            Some("a-b")
        );
        assert_eq!(
            shell_word(b"a;-b").map(|word| word.to_string()).as_deref(),
            Some("'a;-b'")
        );
        assert_eq!(
            shell_path(b"/a/-b").map(|word| word.to_string()).as_deref(),
            Some("/a/-b")
        );
    }

    #[test]
    fn shell_path_quotes_a_space() {
        let spaced: &[u8] = b"/home/me/My Projects/ws";
        assert_eq!(
            shell_path(spaced).map(|word| word.to_string()).as_deref(),
            Some("'/home/me/My Projects/ws'")
        );
        assert_eq!(
            shell_path(b"/a/b").map(|word| word.to_string()).as_deref(),
            Some("/a/b")
        );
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

    /// Where the expression that starts at `from` in `source` ends: at the
    /// brace that closes it when it opens with one, else before the first
    /// `,` or `;` outside every bracket, or before the bracket that closes
    /// what holds it. Strings and line comments are skipped whole.
    fn expression_end(source: &str, from: usize) -> usize {
        let bytes = source.as_bytes();
        let start = from + source[from..].len() - source[from..].trim_start().len();
        let block = bytes.get(start) == Some(&b'{');
        let (mut depth, mut at) = (0_usize, start);
        while at < bytes.len() {
            match bytes[at] {
                b'"' => {
                    at += 1;
                    while at < bytes.len() && bytes[at] != b'"' {
                        at += if bytes[at] == b'\\' { 2 } else { 1 };
                    }
                }
                b'/' if bytes.get(at + 1) == Some(&b'/') => {
                    at += source[at..].find('\n').unwrap_or(source.len() - at);
                    continue;
                }
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' if depth == 0 => return at,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if block && depth == 0 {
                        return at + 1;
                    }
                }
                b',' | b';' if depth == 0 => return at,
                _ => {}
            }
            at += 1;
        }
        bytes.len()
    }

    /// Whether the block that closes just before `at` in `source` is the
    /// body of an `if let`: its opening brace is found by counting braces
    /// back, those of format strings included, which come in pairs.
    fn after_if_let(source: &str, at: usize) -> bool {
        let bytes = source.as_bytes();
        let (mut depth, mut open) = (0_usize, at);
        while open > 0 {
            open -= 1;
            match bytes[open] {
                b'}' => depth += 1,
                b'{' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
        let head = &source[..open];
        head.rfind("if ")
            .is_some_and(|start| head[start..].starts_with("if let "))
    }

    /// The lines of `source` where a shell word is given another form of the
    /// name when there is none: `shell_word(..)` or `shell_path(..)` made a
    /// string in a chain whose fallback is no fixed text, which a command
    /// written later, in a piece of its own, would then hold.
    fn other_forms(source: &str) -> Vec<usize> {
        const FORMS: [&str; 7] = [
            "shown(",
            "quoted(",
            "prose_",
            "c_quote(",
            "from_utf8_lossy(",
            ".display()",
            "{",
        ];
        let mut lines = Vec::new();
        for call in ["shell_word(", "shell_path("] {
            for (at, _) in source.match_indices(call) {
                let chain = &source[at..expression_end(source, at)];
                if !chain.contains(".to_string()") {
                    continue;
                }
                let other = fallback_branches(chain)
                    .into_iter()
                    .any(|(_, branch)| FORMS.iter().any(|form| branch.contains(form)));
                if other {
                    lines.push(source[..at].matches('\n').count() + 1);
                }
            }
        }
        lines
    }

    /// The fallbacks in `source`, each with its line: what runs when an
    /// `Option` is `None`, in every shape the source writes one. A
    /// `None` or `_` match arm, the argument of `unwrap_or` and
    /// `unwrap_or_else`, the default of `map_or` and `map_or_else`, and
    /// the block of a `let ... else`, and the `else` of an `if let`.
    fn fallback_branches(source: &str) -> Vec<(usize, &str)> {
        const OPENINGS: [&str; 7] = [
            "None =>",
            "_ =>",
            ".unwrap_or(",
            ".unwrap_or_else(",
            ".map_or(",
            ".map_or_else(",
            " else {",
        ];
        let mut found = Vec::new();
        for opening in OPENINGS {
            for (at, _) in source.match_indices(opening) {
                // `} else {` belongs to an `if`, which is a fallback only
                // when it is an `if let`.
                if opening == " else {" && source[..at].ends_with('}') && !after_if_let(source, at)
                {
                    continue;
                }
                let from = at + opening.len();
                let from = if opening == " else {" { from - 1 } else { from };
                let line = source[..at].lines().count() + 1;
                found.push((line, &source[from..expression_end(source, from)]));
            }
        }
        found
    }

    /// Whether `code` holds a string literal with a command that takes an
    /// interpolated value: a program and a subcommand that takes a name, as
    /// `unsafe_command_word` lists them, then a `{` before the clause ends.
    fn interpolates_into_a_command(code: &str) -> bool {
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
        let literals = code.split('"').skip(1).step_by(2);
        for literal in literals {
            let words: Vec<&str> = literal.split([' ', '\t']).collect();
            for (at, word) in words.iter().enumerate() {
                let program = word.rsplit(['(', 'n']).next().unwrap_or(word);
                let program = if word.ends_with("git") || word.ends_with("wsx") {
                    &word[word.len() - 3..]
                } else {
                    program
                };
                let verb = words.get(at + 1).copied().unwrap_or_default();
                let starts = match program {
                    "cd" | "rmdir" => at + 1,
                    "git" | "wsx" if VERBS.contains(&verb) => at + 2,
                    _ => continue,
                };
                for word in &words[starts.min(words.len())..] {
                    if word.contains('{') {
                        return true;
                    }
                    if word.ends_with([',', ';', '.', ':', ')']) {
                        break;
                    }
                }
            }
        }
        false
    }

    /// The lines of `source` where a fallback builds a command around a
    /// value: with no shell word in hand, whatever it interpolates is another
    /// form of the name.
    fn fallbacks(source: &str) -> Vec<usize> {
        let mut lines: Vec<usize> = fallback_branches(source)
            .into_iter()
            .filter(|(_, branch)| interpolates_into_a_command(branch))
            .map(|(line, _)| line)
            .collect();
        lines.sort_unstable();
        lines.dedup();
        lines
    }

    /// D-41 (W3, #140): no fallback in `src` builds a command around a
    /// value. Where `shell_word` or `shell_path` gives `None` the caller
    /// prints prose, and a command written there instead is how `wsx init`
    /// came to print `git merge` with a raw name. The words themselves
    /// cannot fall back: `ShellWord` has no constructor from a string, so
    /// `shell_word(raw).unwrap_or_else(|| other_form)` does not compile.
    ///
    /// A word turned into a string and given another form of the name as its
    /// fallback is found too, for a command put together in pieces.
    ///
    /// Controls: each fallback shape the source uses, written with a command
    /// in its fallback, is found, and the same code as the source has it,
    /// with prose there, is not.
    ///
    /// Not seen: a command pushed onto a string piece by piece from a name
    /// that never went through `shell_word`; the output properties of each
    /// report are the guard for that.
    #[test]
    fn no_caller_falls_back_from_a_shell_word() {
        // Shape, the source's form, and that form with a command for prose.
        let shapes: [(&str, &str, &str); 8] = [
            (
                "if let, else",
                "let how = if let Some(word) = shell_word(name) {\n    format!(\"git merge {word}\")\n} else {\n    \"merge it by hand\".to_owned()\n};\n",
                "let how = if let Some(word) = shell_word(name) {\n    format!(\"git merge {word}\")\n} else {\n    format!(\"git merge {}\", shown(name))\n};\n",
            ),
            (
                "map, then unwrap_or_else",
                "let how = shell_word(name).map(|word| format!(\"git update-ref -d {word}\"))\n    .unwrap_or_else(|| \"by hand\".to_owned());\n",
                "let how = shell_word(name).map(|word| format!(\"git update-ref -d {word}\"))\n    .unwrap_or_else(|| format!(\"git update-ref -d {}\", shown(name)));\n",
            ),
            (
                "map_or_else",
                "let how = shell_word(integration).map_or_else(\n    || \"by hand\".to_owned(),\n    |word| format!(\"(git merge {word})\"),\n);\n",
                "let how = shell_word(integration).map_or_else(\n    || format!(\"(git merge {target})\"),\n    |word| format!(\"(git merge {word})\"),\n);\n",
            ),
            (
                "map_or",
                "let command = shell_word(short).map_or(String::new(), |word| format!(\" (git switch {word})\"));\n",
                "let command = shell_word(short).map_or(format!(\" (git switch {})\", shown(short)), |word| format!(\" (git switch {word})\"));\n",
            ),
            (
                "a None arm",
                "match shell_word(blocker) {\n    Some(word) => write!(f, \"Delete it:\\n\\tgit update-ref --no-deref -d {word}\"),\n    None => write!(f, \"Delete it by hand.\"),\n}\n",
                "match shell_word(blocker) {\n    Some(word) => write!(f, \"Delete it:\\n\\tgit update-ref --no-deref -d {word}\"),\n    None => write!(f, \"Delete it:\\n\\tgit update-ref --no-deref -d {}\", shown(blocker)),\n}\n",
            ),
            (
                "a fallback in a later statement",
                "let word = shell_path(bytes);\nwrite!(f, \"{head}; to undo the merge run\")?;\nmatch word {\n    Some(word) => write!(f, \":\\n\\tgit -C {word} reset --merge\"),\n    None => write!(f, \" git reset --merge in that worktree.\"),\n}\n",
                "let word = shell_path(bytes);\nwrite!(f, \"{head}; to undo the merge run\")?;\nmatch word {\n    Some(word) => write!(f, \":\\n\\tgit -C {word} reset --merge\"),\n    None => write!(f, \":\\n\\tgit -C {} reset --merge\", shown(bytes)),\n}\n",
            ),
            (
                "a wildcard arm",
                "match (path, shell_word(&report.branch)) {\n    (Some(path), Some(branch)) => format!(\"cd {path} && wsx land {branch}\"),\n    _ => \"run wsx land in that worktree\".to_owned(),\n}\n",
                "match (path, shell_word(&report.branch)) {\n    (Some(path), Some(branch)) => format!(\"cd {path} && wsx land {branch}\"),\n    _ => format!(\"cd {} && wsx land {}\", shown(dir), shown(name)),\n}\n",
            ),
            (
                "let else",
                "let Some(word) = shell_word(name) else {\n    return \"merge it by hand\".to_owned();\n};\nformat!(\"git merge {word}\")\n",
                "let Some(word) = shell_word(name) else {\n    return format!(\"git merge {}\", shown(name));\n};\nformat!(\"git merge {word}\")\n",
            ),
        ];
        for (shape, sound, unsound) in shapes {
            assert_eq!(
                fallbacks(sound),
                Vec::<usize>::new(),
                "{shape}: the source's form"
            );
            assert_eq!(
                fallbacks(unsound).len(),
                1,
                "{shape}: a command in the fallback"
            );
        }
        // An `if` that is no `if let` chooses between commands freely.
        let plain = "let how = if detached {\n    format!(\"git switch {word}\")\n} else {\n    format!(\"git checkout {word}\")\n};\n";
        assert_eq!(fallbacks(plain), Vec::<usize>::new(), "a plain if");
        let pieces = "let word = shell_word(name).map(|word| word.to_string());\nlet word = word.unwrap_or_default();\n";
        assert_eq!(other_forms(pieces), Vec::<usize>::new(), "an empty word");
        let pieces = "let word = shell_word(name).map(|word| word.to_string()).unwrap_or_else(|| shown(name));\nlet command = format!(\"git merge {word}\");\n";
        assert_eq!(other_forms(pieces), [1], "another form for the word");
        let mut files = Vec::new();
        rust_files(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut files,
        );
        assert!(files.len() > 20, "{} files", files.len());
        let mut found = Vec::new();
        let mut calls = 0;
        for file in files {
            let source = std::fs::read_to_string(&file).expect("read a source file");
            // The tests below a module name these shapes on purpose.
            let shipped = source
                .split("#[cfg(test)]\nmod tests")
                .next()
                .unwrap_or_default();
            calls +=
                shipped.matches("shell_word(").count() + shipped.matches("shell_path(").count();
            // `key` there is one of wsx's own config keys, a `&'static str`
            // of the error: no name is behind it.
            let shipped = shipped.replace("git config --local {key} <remote>", "");
            for line in fallbacks(&shipped).into_iter().chain(other_forms(&shipped)) {
                found.push(format!("{}:{line}", file.display()));
            }
        }
        assert!(
            calls > 30,
            "control: the scan read {calls} shell word calls"
        );
        assert!(found.is_empty(), "a command in a fallback: {found:?}");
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

    /// D-41 (W4): a name in display quoting inside a command is found, in
    /// the two forms `c_quote` gives a printable name, and so is a name
    /// `shell_word` has no form for, however it is quoted. Controls: the
    /// same names in a sentence, and a name with a double quote as
    /// `shell_word` writes it, are not.
    #[test]
    fn a_display_quoted_name_in_a_command_is_found() {
        let found = |text: &str, name: &[u8]| super::unsafe_command_word(text, name);
        let (slashed, quoted) = (br"zq\qz".as_slice(), br#"zq"qz"#.as_slice());
        assert_eq!(
            found(r#"zq"qz is not merged; merge "zq\"qz" by hand."#, quoted),
            None
        );
        assert_eq!(found("\tgit merge 'zq\"qz/develop'", quoted), None);
        assert_eq!(
            found(
                r#"merge "zq\\qz" into the workspace branch by hand"#,
                slashed
            ),
            None
        );
        assert!(found("\tgit merge \"zq\\\"qz\"", quoted).is_some());
        assert!(found(r#"merge it (git merge "zq\"qz/develop"), then"#, quoted).is_some());
        assert!(found("\tgit merge \"zq\\\\qz\"", slashed).is_some());
        assert!(found(r#"merge it (git merge "zq\\qz"), then"#, slashed).is_some());
        assert!(found("\tgit merge 'zq\\qz'", slashed).is_some());
        assert!(found("\tcd \"zq\\\\qz\" && wsx sync", slashed).is_some());
    }
}
