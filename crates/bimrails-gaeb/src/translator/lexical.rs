//! Lexical forms of XSD built-in types that the generated models keep as text:
//! patterns, `NCName` and the release month of `tgVersDate`.

use regex::Regex;
use std::sync::LazyLock;

// XSD 1.0 Part 2, appendix F. A wildcard excludes both CR and LF.
#[expect(
    clippy::expect_used,
    reason = "only constants and the bundled XSD catalog supply patterns"
)]
pub(crate) fn pattern(expression: &str) -> Regex {
    Regex::new(&format!(r"\A(?R:{expression})\z")).expect("invalid built-in GAEB pattern")
}

// XML 1.0 §2.3, Namespaces in XML §3. NCName excludes colons from Name.
pub(crate) static NC_NAME: LazyLock<Regex> = LazyLock::new(|| {
    const FIRST: &str = concat!(
        r"a-zA-Z_\x{C0}-\x{D6}\x{D8}-\x{F6}\x{F8}-\x{2FF}\x{370}-\x{37D}\x{37F}-\x{1FFF}",
        r"\x{200C}-\x{200D}\x{2070}-\x{218F}\x{2C00}-\x{2FEF}\x{3001}-\x{D7FF}",
        r"\x{F900}-\x{FDCF}\x{FDF0}-\x{FFFD}\x{10000}-\x{EFFFF}"
    );
    const EXTRA: &str = r"0-9.\-\x{B7}\x{300}-\x{36F}\x{203F}-\x{2040}";
    pattern(&format!("[{FIRST}][{FIRST}{EXTRA}]*"))
});

// XSD 1.0 Part 2 §3.2.10. Only the month identifies a GAEB release.
// Missing or malformed values remain schema errors.
pub(crate) fn year_month(value: &str) -> Option<&str> {
    static MONTH: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"(-?[0-9]{4,}-(?:0[1-9]|1[0-2]))(?:Z|[+-](?:(?:0[0-9]|1[0-3]):[0-5][0-9]|14:00))?")
    });
    let text = value.trim_matches([' ', '\t', '\n', '\r']);
    Some(MONTH.captures(text)?.get(1)?.as_str())
}
