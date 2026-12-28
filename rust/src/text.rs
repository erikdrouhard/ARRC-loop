//! Text rules shared by the stages. They follow JavaScript, so that both versions of ARRC
//! read a draft the same way.

use std::sync::LazyLock;

use regex::Regex;

/// The characters JavaScript's `\s` matches. Rust's `\s` differs: it has U+0085, not U+FEFF.
const JS_SPACE: &str =
    r"(?u:[\t-\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}])";

/// Compiles a pattern to match as a JavaScript regex with the `i` flag does: `\b`, `\w`, `\d`
/// and case are ASCII, and `\s` is JavaScript's.
pub(crate) fn compile(pattern: &str) -> Regex {
    let pattern = format!("(?i-u){}", pattern.replace(r"\s", JS_SPACE));
    Regex::new(&pattern).expect("built-in patterns are valid")
}

/// Declares patterns that compile on first use. See [`compile`].
macro_rules! patterns {
    ($($(#[$doc:meta])* $name:ident = $pattern:expr;)+) => {$(
        $(#[$doc])*
        pub(crate) static $name: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| $crate::text::compile($pattern));
    )+};
}
pub(crate) use patterns;

static SENTENCE_END: LazyLock<Regex> = LazyLock::new(|| compile(r"[.!?]\s+"));

fn is_js_space(c: char) -> bool {
    c == '\u{FEFF}' || (c != '\u{85}' && c.is_whitespace())
}

fn is_stop(c: char) -> bool {
    matches!(c, '.' | '!' | '?')
}

pub(crate) fn trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// Splits after `.`, `!` or `?` when whitespace follows, dropping that whitespace.
pub(crate) fn sentences(s: &str) -> impl Iterator<Item = &str> {
    let mut from = 0;
    let ends = SENTENCE_END.find_iter(s).map(|m| (m.start() + 1, m.end()));
    ends.chain([(s.len(), s.len())]).map(move |(end, next)| {
        let sentence = &s[from..end];
        from = next;
        sentence
    })
}

/// The number of non-blank pieces between stops, at least 1.
pub(crate) fn sentence_count(s: &str) -> usize {
    s.split(is_stop).filter(|piece| !trim(piece).is_empty()).count().max(1)
}

/// The text before the first stop or newline.
pub(crate) fn opening(s: &str) -> &str {
    let s = trim(s);
    let end = s.find(|c| is_stop(c) || c == '\n').unwrap_or(s.len());
    trim(&s[..end])
}

/// What JavaScript's `length` counts.
pub(crate) fn utf16_len(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// The bytes that at most `limit` UTF-16 units of `chars` take.
fn bytes_within(chars: impl Iterator<Item = char>, limit: usize) -> usize {
    let mut units = 0;
    chars
        .take_while(|c| {
            units += c.len_utf16();
            units <= limit
        })
        .map(char::len_utf8)
        .sum()
}

/// At most the first `limit` UTF-16 units of `s`.
pub(crate) fn clip(s: &str, limit: usize) -> &str {
    &s[..bytes_within(s.chars(), limit)]
}

/// `s[start..end]`, with up to `reach` UTF-16 units more on each side.
pub(crate) fn around(s: &str, start: usize, end: usize, reach: usize) -> &str {
    let before = bytes_within(s[..start].chars().rev(), reach);
    let after = bytes_within(s[end..].chars(), reach);
    &s[start - before..end + after]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_follow_javascript() {
        let always = compile(r"\balways\b");
        assert!(always.is_match("It ALWAYS works") && always.is_match("always-on"));
        assert!(!always.is_match("_always") && !always.is_match("sideways"));
        // JavaScript's word characters are ASCII, so é ends a word.
        assert!(always.is_match("éalways"));
        // Rust would match ſ as an s here, and JavaScript does not.
        assert!(!compile(r"\bso\b").is_match("ſo"));
        let pair = compile(r"\bis\s+safe\b");
        assert!(pair.is_match("is\u{FEFF}\u{A0}safe") && !pair.is_match("is\u{85}safe"));
    }

    #[test]
    fn sentences_split_after_a_stop_and_whitespace() {
        let split: Vec<_> = sentences("a. b!\u{A0}c?d").collect();
        assert_eq!(split, ["a.", "b!", "c?d"]);
        assert_eq!(sentences("").collect::<Vec<_>>(), [""]);
        assert_eq!(sentence_count("Wait... what?! ok"), 3);
        assert_eq!(sentence_count("..."), 1);
        assert_eq!(opening("  One two. Three"), "One two");
    }

    #[test]
    fn trimming_follows_javascript() {
        assert_eq!(trim("\u{FEFF}\u{A0} a\u{85} \n"), "a\u{85}");
    }

    #[test]
    fn limits_count_utf16_units_and_keep_characters_whole() {
        assert_eq!(utf16_len("a😀é"), 4);
        assert_eq!((clip("a😀b", 2), clip("a😀b", 3)), ("a", "a😀"));
        assert_eq!(around("😀éxé😀", 6, 7, 2), "éxé");
        assert_eq!(around("😀éxé😀", 6, 7, 3), "😀éxé😀");
    }
}
