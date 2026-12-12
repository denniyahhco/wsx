//! Literal scope selection over Git's raw commit subjects.

/// Whether a conventional-commit subject names the scope or a numbered
/// subdivision of it.
pub fn matches(subject: &[u8], scope: &[u8]) -> bool {
    let Some(type_end) = subject.iter().position(|byte| !byte.is_ascii_lowercase()) else {
        return false;
    };
    if type_end == 0 {
        return false;
    }
    let Some(rest) = subject[type_end..].strip_prefix(b"(") else {
        return false;
    };
    let Some(scope_end) = rest.iter().position(|&byte| byte == b')') else {
        return false;
    };
    let Some(suffix) = rest[..scope_end].strip_prefix(scope) else {
        return false;
    };
    if !suffix.is_empty()
        && !suffix
            .strip_prefix(b"-")
            .is_some_and(|digits| !digits.is_empty() && digits.iter().all(u8::is_ascii_digit))
    {
        return false;
    }
    let delimiter = &rest[scope_end + 1..];
    delimiter
        .strip_prefix(b"!")
        .unwrap_or(delimiter)
        .starts_with(b": ")
}

#[cfg(test)]
mod tests {
    use super::matches;

    fn assert_cases(cases: &[(&[u8], &[u8], bool)]) {
        for &(subject, scope, expected) in cases {
            assert_eq!(
                matches(subject, scope),
                expected,
                "subject {subject:?}, scope {scope:?}"
            );
        }
    }

    #[test]
    fn matches_the_scope_and_its_numbered_form() {
        assert_cases(&[
            (b"feat(7): plain", b"7", true),
            (b"feat(7-02): numbered", b"7", true),
            (b"feat(7-2): short", b"7", true),
            (b"feat(7-02): exact numbered", b"7-02", true),
            (b"docs(7-abc): letters", b"7", false),
            (b"docs(7-): empty suffix", b"7", false),
            (b"docs(7-1-2): multiple suffixes", b"7", false),
            (b"docs(70): other", b"7", false),
            (b"fix: unscoped", b"7", false),
            (b"feat(releases.7): literal dot", b"releases.7", true),
            (b"feat(releasesx7): different byte", b"releases.7", false),
        ]);
    }

    #[test]
    fn does_not_strip_zero_padding() {
        assert_cases(&[
            (b"feat(7): unpadded", b"07", false),
            (b"feat(07): padded", b"7", false),
            (b"feat(07-02): padded match", b"07", true),
        ]);
    }

    #[test]
    fn does_not_accept_a_phase_prefix() {
        assert_cases(&[
            (b"feat(phase-7): prefixed", b"7", false),
            (b"feat(phase-7-02): exact prefix", b"phase-7", true),
        ]);
    }

    #[test]
    fn needs_the_colon_and_space() {
        assert_cases(&[
            (b"feat(7):no space", b"7", false),
            (b"feat(7) no colon", b"7", false),
            (b"feat(7) : space before colon", b"7", false),
            (b"Feat(7): uppercase type", b"7", false),
            (b"feat2(7): digit in type", b"7", false),
            (b"(7): missing type", b"7", false),
        ]);
    }

    #[test]
    fn accepts_the_breaking_marker() {
        assert_cases(&[
            (b"fix(7)!: breaking", b"7", true),
            (b"fix(7-1)!: numbered breaking", b"7", true),
            (b"fix(7)!!: repeated", b"7", false),
        ]);
    }

    #[test]
    fn compares_bytes_not_characters() {
        assert_cases(&[
            (b"feat(\xff-02): bytes", b"\xff", true),
            (b"feat(\xff): bytes", b"\xfe", false),
            (b"feat(7-\xd9\xa1): non-ASCII digit", b"7", false),
        ]);
    }
}
