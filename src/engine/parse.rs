//! The text resolver for `%identifier_params%` and `{identifier_params}`.
//!
//! The rules mirror the Soulshale host (one pass, no rescan of values) and add what the host
//! does not do:
//!
//! * the head and the tail character are `%` and `%`, or `{` and `}`;
//! * the text between them is the *inner text*. It is split at the first `_` into the
//!   identifier (lower-cased) and the parameters (case kept). An inner text without `_` is an
//!   identifier without parameters (`%player%`);
//! * an empty identifier or an inner text with white space is not a placeholder: the head stays
//!   as it is and scanning goes on right after it (`100% sure %player_name%` works);
//! * a head without a tail stays as it is;
//! * a placeholder nobody resolves (the lookup returns `None`) stays exactly as written;
//! * **nesting**: before a placeholder is looked up, the placeholders inside its parameters
//!   are resolved. Inside `%...%` the parameters may hold `{...}` placeholders
//!   (`%math_{player_level}*2%`); inside `{...}` they may hold `{...}` (balanced braces) and
//!   `%...%` ones. Values are never scanned again, so a value that looks like a placeholder
//!   stays text;
//! * **escapes**: `\%` is a literal `%`, `\{` a literal `{` and `\}` a literal `}` (the
//!   backslash is dropped). Only the characters of the syntax being resolved are unescaped, so
//!   a `%` pass leaves `\{` for a later `{}` pass. A backslash before anything else is text;
//! * **limits**: nesting goes at most [`Options::max_depth`] levels deep (deeper placeholders stay
//!   as written) and the output is cut at [`Options::max_len`] bytes, so neither a cyclic
//!   expansion nor a huge input can run away.
//!
//! Nothing here knows the SDK: the lookup is a closure.

use std::collections::HashMap;

/// The default for [`Options::max_depth`].
pub const DEFAULT_MAX_DEPTH: usize = 4;
/// The default for [`Options::max_len`] (64 KiB).
pub const DEFAULT_MAX_LEN: usize = 64 * 1024;

/// Which placeholders a pass resolves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Syntax {
    /// `%identifier_params%`.
    Percent,
    /// `{identifier_params}`.
    Bracket,
    /// Both in one left-to-right pass.
    Both,
}

impl Syntax {
    fn percent(self) -> bool {
        matches!(self, Self::Percent | Self::Both)
    }

    fn bracket(self) -> bool {
        matches!(self, Self::Bracket | Self::Both)
    }

    fn escapable(self, byte: u8) -> bool {
        match byte {
            b'%' => self.percent(),
            b'{' | b'}' => self.bracket(),
            _ => false,
        }
    }
}

/// Limits and switches of a resolve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// How many levels of placeholders inside parameters are resolved. Deeper ones stay as
    /// written. Default [`DEFAULT_MAX_DEPTH`].
    pub max_depth: usize,
    /// The output is cut at this many bytes (on a character boundary). Default
    /// [`DEFAULT_MAX_LEN`].
    pub max_len: usize,
    /// Whether `\%`, `\{` and `\}` are escapes. Default true.
    pub escapes: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            max_depth: DEFAULT_MAX_DEPTH,
            max_len: DEFAULT_MAX_LEN,
            escapes: true,
        }
    }
}

/// A placeholder found in a text, for tools that list them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The text as written, with head and tail.
    pub raw: String,
    /// The identifier, lower-cased.
    pub identifier: String,
    /// The parameters as written (may hold nested placeholders).
    pub params: String,
    /// Whether it is a `{}` placeholder.
    pub bracket: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    /// Plain text `start..end`.
    Lit(usize, usize),
    /// An escaped character at this byte index.
    Escaped(usize),
    /// A placeholder.
    Token(Token),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Token {
    start: usize,
    end: usize,
    inner_start: usize,
    inner_end: usize,
    bracket: bool,
}

/// Splits the inner text of a placeholder into identifier and parameters, or `None` when it
/// is not a placeholder (empty identifier, white space inside).
pub fn split_inner(inner: &str) -> Option<(&str, &str)> {
    if inner.chars().any(char::is_whitespace) {
        return None;
    }
    let (id, params) = inner.split_once('_').unwrap_or((inner, ""));
    if id.is_empty() {
        return None;
    }
    Some((id, params))
}

/// The index of the next unescaped `%` at or after `from`.
fn find_percent(bytes: &[u8], from: usize, escapes: bool) -> Option<usize> {
    let mut j = from;
    while j < bytes.len() {
        if escapes && bytes[j] == b'\\' && bytes.get(j + 1) == Some(&b'%') {
            j += 2;
            continue;
        }
        if bytes[j] == b'%' {
            return Some(j);
        }
        j += 1;
    }
    None
}

/// Matches every unescaped `{` with its `}` (balanced).
fn match_braces(bytes: &[u8], syntax: Syntax, escapes: bool) -> HashMap<usize, usize> {
    let mut pairs = HashMap::new();
    let mut stack = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if escapes && bytes.get(i + 1).is_some_and(|&b| syntax.escapable(b)) => {
                i += 2;
                continue;
            }
            b'{' => stack.push(i),
            b'}' => {
                if let Some(open) = stack.pop() {
                    pairs.insert(open, i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    pairs
}

fn scan(text: &str, syntax: Syntax, escapes: bool) -> Vec<Piece> {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let pairs = if syntax.bracket() && bytes.contains(&b'{') {
        match_braces(bytes, syntax, escapes)
    } else {
        HashMap::new()
    };
    let mut pieces = Vec::new();
    let mut lit = 0;
    let mut i = 0;
    let mut percent_left = syntax.percent();
    while i < n {
        let b = bytes[i];
        if escapes && b == b'\\' && bytes.get(i + 1).is_some_and(|&c| syntax.escapable(c)) {
            if lit < i {
                pieces.push(Piece::Lit(lit, i));
            }
            pieces.push(Piece::Escaped(i + 1));
            i += 2;
            lit = i;
            continue;
        }
        if b == b'%' && percent_left {
            match find_percent(bytes, i + 1, escapes) {
                Some(j) => {
                    if split_inner(&text[i + 1..j]).is_some() {
                        if lit < i {
                            pieces.push(Piece::Lit(lit, i));
                        }
                        pieces.push(Piece::Token(Token {
                            start: i,
                            end: j + 1,
                            inner_start: i + 1,
                            inner_end: j,
                            bracket: false,
                        }));
                        i = j + 1;
                        lit = i;
                        continue;
                    }
                }
                None => percent_left = false,
            }
        } else if b == b'{'
            && let Some(&close) = pairs.get(&i)
            && split_inner(&text[i + 1..close]).is_some()
        {
            if lit < i {
                pieces.push(Piece::Lit(lit, i));
            }
            pieces.push(Piece::Token(Token {
                start: i,
                end: close + 1,
                inner_start: i + 1,
                inner_end: close,
                bracket: true,
            }));
            i = close + 1;
            lit = i;
            continue;
        }
        i += 1;
    }
    if lit < n {
        pieces.push(Piece::Lit(lit, n));
    }
    pieces
}

/// Cuts `text` to at most `max` bytes on a character boundary.
pub fn truncate_boundary(text: &mut String, max: usize) {
    if text.len() <= max {
        return;
    }
    let mut cut = max;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    text.truncate(cut);
}

/// What the resolver asks for each placeholder: `(identifier lower-cased, parameters)`.
/// `None` leaves the placeholder as written.
pub type Lookup<'a> = dyn FnMut(&str, &str) -> Option<String> + 'a;

/// Resolves the placeholders of `text` for a [`Syntax`]. See the module documentation.
pub fn resolve(text: &str, syntax: Syntax, options: &Options, lookup: &mut Lookup<'_>) -> String {
    resolve_level(text, syntax, options, 0, lookup)
}

fn resolve_level(
    text: &str,
    syntax: Syntax,
    options: &Options,
    level: usize,
    lookup: &mut Lookup<'_>,
) -> String {
    let mut out = String::with_capacity(text.len().min(options.max_len));
    for piece in scan(text, syntax, options.escapes) {
        if out.len() >= options.max_len {
            break;
        }
        match piece {
            Piece::Lit(a, b) => out.push_str(&text[a..b]),
            Piece::Escaped(i) => out.push_str(&text[i..=i]),
            Piece::Token(token) => {
                let inner = &text[token.inner_start..token.inner_end];
                let Some((id, params)) = split_inner(inner) else {
                    out.push_str(&text[token.start..token.end]);
                    continue;
                };
                let nested = if token.bracket {
                    Syntax::Both
                } else {
                    Syntax::Bracket
                };
                let needs_nesting = level < options.max_depth
                    && params
                        .bytes()
                        .any(|b| b == b'{' || b == b'\\' || (token.bracket && b == b'%'));
                let value = if needs_nesting {
                    let params = resolve_level(params, nested, options, level + 1, lookup);
                    lookup(&id.to_lowercase(), &params)
                } else {
                    lookup(&id.to_lowercase(), params)
                };
                match value {
                    Some(value) => out.push_str(&value),
                    None => out.push_str(&text[token.start..token.end]),
                }
            }
        }
    }
    truncate_boundary(&mut out, options.max_len);
    out
}

/// Whether `text` holds at least one placeholder of the syntax (escapes honoured). A text
/// like `100% sure` has none.
pub fn contains_placeholders(text: &str, syntax: Syntax) -> bool {
    scan(text, syntax, true)
        .iter()
        .any(|piece| matches!(piece, Piece::Token(_)))
}

/// Every outermost placeholder of the text, in order.
pub fn find(text: &str, syntax: Syntax) -> Vec<Found> {
    scan(text, syntax, true)
        .into_iter()
        .filter_map(|piece| {
            let Piece::Token(t) = piece else { return None };
            let (id, params) = split_inner(&text[t.inner_start..t.inner_end])?;
            Some(Found {
                raw: text[t.start..t.end].to_owned(),
                identifier: id.to_lowercase(),
                params: params.to_owned(),
                bracket: t.bracket,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lookup over a few fixed values.
    fn table(id: &str, params: &str) -> Option<String> {
        match (id, params) {
            ("player", "name") => Some("Steve".into()),
            ("player", "level") => Some("5".into()),
            ("player", "") => Some("P".into()),
            ("math", p) => {
                let (a, b) = p.split_once('*')?;
                Some((a.parse::<i64>().ok()? * b.parse::<i64>().ok()?).to_string())
            }
            ("echo", p) => Some(p.to_owned()),
            ("empty", _) => Some(String::new()),
            ("upper", p) => Some(p.to_uppercase()),
            _ => None,
        }
    }

    fn run(text: &str, syntax: Syntax) -> String {
        resolve(text, syntax, &Options::default(), &mut table)
    }

    fn pct(text: &str) -> String {
        run(text, Syntax::Percent)
    }

    fn brk(text: &str) -> String {
        run(text, Syntax::Bracket)
    }

    #[test]
    fn resolves_a_simple_percent_placeholder() {
        assert_eq!(pct("Hi %player_name%!"), "Hi Steve!");
    }

    #[test]
    fn resolves_a_simple_bracket_placeholder() {
        assert_eq!(brk("Hi {player_name}!"), "Hi Steve!");
    }

    #[test]
    fn syntaxes_do_not_mix_unless_both() {
        assert_eq!(pct("{player_name}"), "{player_name}");
        assert_eq!(brk("%player_name%"), "%player_name%");
        assert_eq!(
            run("%player_name% {player_name}", Syntax::Both),
            "Steve Steve"
        );
    }

    #[test]
    fn identifier_without_params() {
        assert_eq!(pct("%player%"), "P");
        assert_eq!(brk("{player}"), "P");
    }

    #[test]
    fn identifier_is_lower_cased_but_params_keep_case() {
        assert_eq!(pct("%PLAYER_name%"), "Steve");
        assert_eq!(pct("%ECHO_HeLLo%"), "HeLLo");
        assert_eq!(pct("%echo_a_B_c%"), "a_B_c");
    }

    #[test]
    fn empty_params_after_underscore() {
        assert_eq!(pct("%echo_%"), "");
        assert_eq!(pct("%nope_%"), "%nope_%");
    }

    #[test]
    fn unresolved_stays_exactly_as_written() {
        assert_eq!(pct("a %nope_x% b"), "a %nope_x% b");
        assert_eq!(pct("%Nope_X%"), "%Nope_X%");
        assert_eq!(brk("{Nope_X}"), "{Nope_X}");
    }

    #[test]
    fn empty_value_replaces_with_nothing() {
        assert_eq!(pct("[%empty_x%]"), "[]");
    }

    #[test]
    fn double_percent_is_literal() {
        assert_eq!(pct("100%% sure"), "100%% sure");
        assert_eq!(pct("%%"), "%%");
        assert_eq!(pct("%%player_name%%"), "%Steve%");
    }

    #[test]
    fn percent_with_a_space_is_literal_and_scanning_continues() {
        assert_eq!(pct("100% sure %player_name%"), "100% sure Steve");
        assert_eq!(pct("50% off, 60% off"), "50% off, 60% off");
    }

    #[test]
    fn unterminated_tokens_stay() {
        assert_eq!(pct("%player_name"), "%player_name");
        assert_eq!(brk("{player_name"), "{player_name");
        assert_eq!(pct("x %"), "x %");
        assert_eq!(brk("{"), "{");
        assert_eq!(brk("}"), "}");
    }

    #[test]
    fn empty_identifier_is_literal() {
        assert_eq!(brk("{}"), "{}");
        assert_eq!(brk("{_x}"), "{_x}");
        assert_eq!(pct("%_x%"), "%_x%");
    }

    #[test]
    fn bracket_with_space_is_literal_but_inner_token_resolves() {
        assert_eq!(brk("{a {player_name}}"), "{a Steve}");
        assert_eq!(brk("{ }"), "{ }");
    }

    #[test]
    fn percent_nests_brackets_in_params() {
        assert_eq!(pct("%math_{player_level}*2%"), "10");
        assert_eq!(pct("%echo_{player_name}%"), "Steve");
    }

    #[test]
    fn bracket_nests_brackets() {
        assert_eq!(brk("{math_{player_level}*3}"), "15");
        assert_eq!(brk("{upper_{echo_{player_name}}}"), "STEVE");
    }

    #[test]
    fn bracket_nests_percent() {
        assert_eq!(brk("{math_%player_level%*3}"), "15");
    }

    #[test]
    fn unresolved_inner_stays_in_params() {
        assert_eq!(pct("%echo_{nope_x}%"), "{nope_x}");
        assert_eq!(brk("{echo_{nope_x}}"), "{nope_x}");
    }

    #[test]
    fn unresolved_outer_keeps_the_original_text() {
        assert_eq!(pct("%nope_{player_name}%"), "%nope_{player_name}%");
    }

    #[test]
    fn values_are_not_rescanned() {
        let mut lookup = |id: &str, _: &str| (id == "a").then(|| "%b_x% {b_x}".to_owned());
        let out = resolve("%a_1%", Syntax::Percent, &Options::default(), &mut lookup);
        assert_eq!(out, "%b_x% {b_x}");
        let out = resolve(
            "%a_1% {a_1}",
            Syntax::Both,
            &Options::default(),
            &mut lookup,
        );
        assert_eq!(out, "%b_x% {b_x} %b_x% {b_x}");
    }

    #[test]
    fn depth_limit_stops_nesting() {
        let text = "{echo_{echo_{echo_{player_name}}}}";
        let shallow = Options {
            max_depth: 1,
            ..Options::default()
        };
        // Level 0 resolves its params once (level 1), which may not nest further.
        let out = resolve(text, Syntax::Bracket, &shallow, &mut table);
        assert_eq!(out, "{echo_{player_name}}");
        let zero = Options {
            max_depth: 0,
            ..Options::default()
        };
        let out = resolve(text, Syntax::Bracket, &zero, &mut table);
        assert_eq!(out, "{echo_{echo_{player_name}}}");
        let deep = Options {
            max_depth: 8,
            ..Options::default()
        };
        assert_eq!(resolve(text, Syntax::Bracket, &deep, &mut table), "Steve");
    }

    #[test]
    fn default_depth_is_four_levels_of_nesting() {
        // five nested echoes: 0 (outer) plus four nested levels resolve, the innermost stays.
        let text = "{echo_{echo_{echo_{echo_{echo_{player_name}}}}}}";
        let out = brk(text);
        assert_eq!(out, "{player_name}");
    }

    #[test]
    fn a_cyclic_lookup_cannot_loop_in_the_parser() {
        // The parser never rescans values, so even a self-referencing value is bounded.
        let mut lookup = |_: &str, _: &str| Some("{loop_x}".to_owned());
        let out = resolve(
            "{loop_x}",
            Syntax::Bracket,
            &Options::default(),
            &mut lookup,
        );
        assert_eq!(out, "{loop_x}");
    }

    #[test]
    fn output_is_capped() {
        let options = Options {
            max_len: 10,
            ..Options::default()
        };
        let mut lookup = |_: &str, _: &str| Some("x".repeat(100));
        let out = resolve("%a_1%%a_2%%a_3%", Syntax::Percent, &options, &mut lookup);
        assert_eq!(out.len(), 10);
    }

    #[test]
    fn output_cap_respects_char_boundaries() {
        let options = Options {
            max_len: 5,
            ..Options::default()
        };
        let out = resolve(
            "aaaa\u{00e9}\u{00e9}",
            Syntax::Percent,
            &options,
            &mut table,
        );
        assert_eq!(out, "aaaa");
    }

    #[test]
    fn huge_input_is_bounded_and_fast() {
        let text = "{".repeat(200_000);
        let out = brk(&text);
        assert_eq!(out.len(), DEFAULT_MAX_LEN);
        let text = "%a_b% ".repeat(100_000);
        let out = resolve(&text, Syntax::Percent, &Options::default(), &mut |_, _| {
            Some("v".into())
        });
        assert!(out.len() <= DEFAULT_MAX_LEN);
        let text = "% ".repeat(100_000);
        assert_eq!(pct(&text).len(), DEFAULT_MAX_LEN);
        let text = format!("{}{}", "{a_".repeat(50_000), "}".repeat(50_000));
        let _ = brk(&text);
    }

    #[test]
    fn unicode_is_kept() {
        assert_eq!(
            pct("\u{00fc}ber %player_name% \u{1f600}"),
            "\u{00fc}ber Steve \u{1f600}"
        );
        assert_eq!(
            pct("%echo_\u{00e4}\u{00f6}\u{00fc}%"),
            "\u{00e4}\u{00f6}\u{00fc}"
        );
        assert_eq!(brk("{echo_\u{1f600}}"), "\u{1f600}");
        assert_eq!(pct("%\u{00c4}CHO_x%"), "%\u{00c4}CHO_x%");
    }

    #[test]
    fn escapes_make_heads_literal() {
        assert_eq!(pct(r"\%player_name\%"), "%player_name%");
        assert_eq!(pct(r"\%player_name%"), "%player_name%");
        assert_eq!(brk(r"\{player_name}"), "{player_name}");
        assert_eq!(brk(r"{echo_a\}b}"), "a}b");
    }

    #[test]
    fn escapes_only_unescape_their_own_syntax() {
        assert_eq!(pct(r"\{x}"), r"\{x}");
        assert_eq!(brk(r"\%x%"), r"\%x%");
        assert_eq!(run(r"\{a\} \%", Syntax::Both), "{a} %");
    }

    #[test]
    fn a_backslash_before_other_text_is_text() {
        assert_eq!(pct(r"a\b %player_name%"), r"a\b Steve");
        assert_eq!(pct("trailing \\"), "trailing \\");
    }

    #[test]
    fn escapes_can_be_switched_off() {
        let options = Options {
            escapes: false,
            ..Options::default()
        };
        let out = resolve(r"\%player_name%", Syntax::Percent, &options, &mut table);
        assert_eq!(out, r"\Steve");
    }

    #[test]
    fn escaped_brace_in_nested_params() {
        assert_eq!(brk(r"{echo_\{player_name\}}"), "{player_name}");
    }

    #[test]
    fn adjacent_tokens() {
        assert_eq!(pct("%player_name%%player_level%"), "Steve5");
        assert_eq!(brk("{player_name}{player_level}"), "Steve5");
    }

    #[test]
    fn contains_placeholders_checks_the_form() {
        assert!(contains_placeholders("a %player_name%", Syntax::Percent));
        assert!(contains_placeholders("a {player_name}", Syntax::Bracket));
        assert!(contains_placeholders("a {player_name}", Syntax::Both));
        assert!(!contains_placeholders("100% sure", Syntax::Both));
        assert!(!contains_placeholders("{}", Syntax::Both));
        assert!(!contains_placeholders("{a b}", Syntax::Both));
        assert!(!contains_placeholders(r"\%player_name\%", Syntax::Both));
        assert!(!contains_placeholders("", Syntax::Both));
        assert!(!contains_placeholders("{player_name", Syntax::Both));
    }

    #[test]
    fn find_lists_outermost_tokens() {
        let found = find("a %Player_Name% b {math_{x}*2}", Syntax::Both);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].identifier, "player");
        assert_eq!(found[0].params, "Name");
        assert!(!found[0].bracket);
        assert_eq!(found[1].raw, "{math_{x}*2}");
        assert_eq!(found[1].params, "{x}*2");
        assert!(found[1].bracket);
    }

    #[test]
    fn split_inner_rules() {
        assert_eq!(split_inner("a_b_c"), Some(("a", "b_c")));
        assert_eq!(split_inner("a"), Some(("a", "")));
        assert_eq!(split_inner("a_"), Some(("a", "")));
        assert_eq!(split_inner(""), None);
        assert_eq!(split_inner("_a"), None);
        assert_eq!(split_inner("a b"), None);
        assert_eq!(split_inner("a\tb"), None);
    }

    #[test]
    fn truncate_boundary_never_splits_a_char() {
        let mut s = String::from("a\u{1f600}b");
        truncate_boundary(&mut s, 3);
        assert_eq!(s, "a");
        let mut s = String::from("abc");
        truncate_boundary(&mut s, 10);
        assert_eq!(s, "abc");
    }

    #[test]
    fn lookup_sees_resolved_params_and_lower_id() {
        let mut seen = Vec::new();
        let mut lookup = |id: &str, params: &str| {
            seen.push((id.to_owned(), params.to_owned()));
            (id == "player").then(|| "Steve".to_owned())
        };
        let _ = resolve(
            "%Outer_x{player_name}y%",
            Syntax::Percent,
            &Options::default(),
            &mut lookup,
        );
        assert_eq!(
            seen,
            [
                ("player".to_owned(), "name".to_owned()),
                ("outer".to_owned(), "xStevey".to_owned())
            ]
        );
    }
}
