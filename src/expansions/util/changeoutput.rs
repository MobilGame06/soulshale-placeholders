//! `%changeoutput_<options>_input:<input>_matcher:<matcher>_ifmatch:<then>_else:<otherwise>%`.
//!
//! Compares `input` with `matcher` and answers `ifmatch` or `else`.
//!
//! * Keys: `input`, `matcher`, `ifmatch`, `else`, `matcherror`. They may come in any order. A
//!   value runs up to the next `_<key>:` marker, so a value may contain `_` (and `:`), but not
//!   the text `_input:`, `_matcher:`, `_ifmatch:`, `_else:` or `_matcherror:`.
//! * Options (before the first key, joined by `_`): one comparison out of `equals` (default),
//!   `!equals` (also `notequals`), `contains`, `!contains`, `startswith`, `endswith`, `>=`, `>`,
//!   `<=`, `<` and `ranged`; the flags `ignorecase` and `ignorecolor` combine with any of them.
//! * `ranged`: the matcher is `<min>..<max>` (inclusive; either side may be left out).
//! * `regex` and `matches` are refused (no regular expression engine): the text stays as written.
//! * The numeric comparisons need numbers on both sides. If not, the `matcherror` text is
//!   answered when given, otherwise the placeholder is not answered.
//! * A missing `ifmatch` or `else` is empty text.

use super::parse_num;
use crate::engine::{Context, format};

expansion!(
    ChangeOutput,
    "changeoutput",
    "Replaces a value by one of two texts, depending on a comparison.",
    [
        "%changeoutput_<options>_input:<input>_matcher:<matcher>_ifmatch:<text>_else:<text>%",
        "%changeoutput_<options>_input:<input>_matcher:<matcher>_ifmatch:<text>_else:<text>_matcherror:<text>%"
    ],
    request
);

fn request(cx: &Context<'_>, params: &str) -> Option<String> {
    let owned;
    let params = if params.contains('%') {
        owned = cx.resolve(params);
        owned.as_str()
    } else {
        params
    };
    answer(params)
}

const KEYS: [&str; 5] = ["input", "matcher", "ifmatch", "else", "matcherror"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Op {
    Equals,
    NotEquals,
    Contains,
    NotContains,
    StartsWith,
    EndsWith,
    Ge,
    Gt,
    Le,
    Lt,
    Ranged,
}

/// The placeholder's answer for `params`.
pub fn answer(params: &str) -> Option<String> {
    let (options, values) = split(params)?;
    let mut op = None;
    let mut ignore_case = false;
    let mut ignore_color = false;
    for option in options.split('_').filter(|o| !o.is_empty()) {
        let new = match option.to_ascii_lowercase().as_str() {
            "ignorecase" => {
                ignore_case = true;
                continue;
            }
            "ignorecolor" | "ignorecolour" => {
                ignore_color = true;
                continue;
            }
            "equals" => Op::Equals,
            "!equals" | "notequals" => Op::NotEquals,
            "contains" => Op::Contains,
            "!contains" | "notcontains" => Op::NotContains,
            "startswith" => Op::StartsWith,
            "endswith" => Op::EndsWith,
            ">=" => Op::Ge,
            ">" => Op::Gt,
            "<=" => Op::Le,
            "<" => Op::Lt,
            "ranged" => Op::Ranged,
            // `regex`, `matches` and anything unknown.
            _ => return None,
        };
        if op.replace(new).is_some() {
            return None;
        }
    }
    let op = op.unwrap_or(Op::Equals);
    let get = |key: &str| values.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let input = get("input")?;
    let matcher = get("matcher")?;
    let then = get("ifmatch").unwrap_or("");
    let otherwise = get("else").unwrap_or("");
    let on_error = get("matcherror");

    let prepare = |s: &str| {
        let mut s = if ignore_color {
            format::strip_colors(s)
        } else {
            s.to_owned()
        };
        if ignore_case {
            s = s.to_lowercase();
        }
        s
    };
    let (a, b) = (prepare(input), prepare(matcher));
    let matched = match op {
        Op::Equals => Some(a == b),
        Op::NotEquals => Some(a != b),
        Op::Contains => Some(a.contains(&b)),
        Op::NotContains => Some(!a.contains(&b)),
        Op::StartsWith => Some(a.starts_with(&b)),
        Op::EndsWith => Some(a.ends_with(&b)),
        Op::Ge | Op::Gt | Op::Le | Op::Lt => match (parse_num(&a), parse_num(&b)) {
            (Some(x), Some(y)) => Some(match op {
                Op::Ge => x >= y,
                Op::Gt => x > y,
                Op::Le => x <= y,
                _ => x < y,
            }),
            _ => None,
        },
        Op::Ranged => ranged(&a, &b),
    };
    match matched {
        Some(true) => Some(then.to_owned()),
        Some(false) => Some(otherwise.to_owned()),
        None => on_error.map(str::to_owned),
    }
}

/// `Some(in range)`, or `None` when the input or the range is not numeric.
fn ranged(input: &str, range: &str) -> Option<bool> {
    let v = parse_num(input)?;
    let (lo, hi) = range.split_once("..")?;
    let lo = if lo.trim().is_empty() {
        f64::NEG_INFINITY
    } else {
        parse_num(lo)?
    };
    let hi = if hi.trim().is_empty() {
        f64::INFINITY
    } else {
        parse_num(hi)?
    };
    if lo == f64::NEG_INFINITY && hi == f64::INFINITY {
        return None;
    }
    Some(v >= lo && v <= hi)
}

/// Splits into the options text and the `(key, value)` pairs. `None` for a repeated key or
/// when no key is present.
fn split(params: &str) -> Option<(&str, Vec<(&'static str, &str)>)> {
    let mut markers: Vec<(usize, &'static str)> = Vec::new();
    for (pos, _) in params.char_indices() {
        if pos != 0 && params.as_bytes()[pos - 1] != b'_' {
            continue;
        }
        for key in KEYS {
            if params[pos..].starts_with(key) && params[pos + key.len()..].starts_with(':') {
                markers.push((pos, key));
                break;
            }
        }
    }
    let first = markers.first()?.0;
    let options = params[..first].trim_end_matches('_');
    let mut values = Vec::new();
    for (i, (pos, key)) in markers.iter().enumerate() {
        if values.iter().any(|(k, _)| k == key) {
            return None;
        }
        let start = pos + key.len() + 1;
        let end = markers
            .get(i + 1)
            .map_or(params.len(), |(next, _)| next.saturating_sub(1).max(start));
        values.push((*key, &params[start..end]));
    }
    Some((options, values))
}

#[cfg(test)]
mod tests {
    use crate::expansions::util::testing::get;

    fn c(params: &str) -> Option<String> {
        get("changeoutput", params)
    }

    fn check(cases: &[(&str, &str)]) {
        for (p, want) in cases {
            assert_eq!(c(p).as_deref(), Some(*want), "{p}");
        }
    }

    #[test]
    fn equals_is_the_default() {
        check(&[
            ("equals_input:a_matcher:a_ifmatch:Y_else:N", "Y"),
            ("equals_input:a_matcher:b_ifmatch:Y_else:N", "N"),
            ("input:a_matcher:a_ifmatch:Y_else:N", "Y"),
            ("_input:a_matcher:a_ifmatch:Y_else:N", "Y"),
            ("equals_input:A_matcher:a_ifmatch:Y_else:N", "N"),
            ("equals_input:_matcher:_ifmatch:Y_else:N", "Y"),
            ("equals_input:a_matcher:a_else:N", ""),
            ("equals_input:a_matcher:b_ifmatch:Y", ""),
            ("equals_input:a_matcher:a_ifmatch:_else:N", ""),
            ("equals_else:N_ifmatch:Y_matcher:a_input:a", "Y"),
        ]);
    }

    #[test]
    fn values_may_contain_underscores_and_colons() {
        check(&[
            (
                "equals_input:a_b_matcher:a_b_ifmatch:yes_it_is_else:no_way",
                "yes_it_is",
            ),
            (
                "equals_input:a_matcher:b_ifmatch:Y_else:no_way:x",
                "no_way:x",
            ),
            ("equals_input:12:30_matcher:12:30_ifmatch:Y_else:N", "Y"),
            ("equals_input:a_matcher:a_ifmatch:__x__else:N", "__x_"),
        ]);
    }

    #[test]
    fn comparisons() {
        check(&[
            ("!equals_input:a_matcher:b_ifmatch:Y_else:N", "Y"),
            ("!equals_input:a_matcher:a_ifmatch:Y_else:N", "N"),
            ("notequals_input:a_matcher:b_ifmatch:Y_else:N", "Y"),
            ("contains_input:hello_matcher:ell_ifmatch:Y_else:N", "Y"),
            ("contains_input:hello_matcher:xyz_ifmatch:Y_else:N", "N"),
            ("!contains_input:hello_matcher:xyz_ifmatch:Y_else:N", "Y"),
            ("startswith_input:hello_matcher:he_ifmatch:Y_else:N", "Y"),
            ("startswith_input:hello_matcher:lo_ifmatch:Y_else:N", "N"),
            ("endswith_input:hello_matcher:lo_ifmatch:Y_else:N", "Y"),
            (">=_input:5_matcher:5_ifmatch:Y_else:N", "Y"),
            (">=_input:4.9_matcher:5_ifmatch:Y_else:N", "N"),
            (">_input:5_matcher:5_ifmatch:Y_else:N", "N"),
            (">_input:5.1_matcher:5_ifmatch:Y_else:N", "Y"),
            ("<=_input:5_matcher:5_ifmatch:Y_else:N", "Y"),
            ("<=_input:6_matcher:5_ifmatch:Y_else:N", "N"),
            ("<_input:4_matcher:5_ifmatch:Y_else:N", "Y"),
            ("<_input:5_matcher:5_ifmatch:Y_else:N", "N"),
            (">_input:-1_matcher:-2_ifmatch:Y_else:N", "Y"),
            (">_input: 10 _matcher:9_ifmatch:Y_else:N", "Y"),
            (">_input:1e3_matcher:999_ifmatch:Y_else:N", "Y"),
        ]);
    }

    #[test]
    fn flags() {
        check(&[
            (
                "ignorecase_equals_input:ABC_matcher:abc_ifmatch:Y_else:N",
                "Y",
            ),
            (
                "equals_ignorecase_input:ABC_matcher:abc_ifmatch:Y_else:N",
                "Y",
            ),
            (
                "ignorecase_contains_input:HELLO_matcher:ell_ifmatch:Y_else:N",
                "Y",
            ),
            (
                "ignorecolor_equals_input:&aHi_matcher:Hi_ifmatch:Y_else:N",
                "Y",
            ),
            (
                "ignorecolor_equals_input:&aHi_matcher:&cHi_ifmatch:Y_else:N",
                "Y",
            ),
            ("equals_input:&aHi_matcher:Hi_ifmatch:Y_else:N", "N"),
            (
                "ignorecase_ignorecolor_equals_input:&aHI_matcher:hi_ifmatch:Y_else:N",
                "Y",
            ),
            ("ignorecase_input:ÄB_matcher:äb_ifmatch:Y_else:N", "Y"),
        ]);
    }

    #[test]
    fn ranged() {
        check(&[
            ("ranged_input:5_matcher:1..10_ifmatch:in_else:out", "in"),
            ("ranged_input:1_matcher:1..10_ifmatch:in_else:out", "in"),
            ("ranged_input:10_matcher:1..10_ifmatch:in_else:out", "in"),
            ("ranged_input:11_matcher:1..10_ifmatch:in_else:out", "out"),
            ("ranged_input:0.5_matcher:1..10_ifmatch:in_else:out", "out"),
            ("ranged_input:-5_matcher:-10..-1_ifmatch:in_else:out", "in"),
            ("ranged_input:5_matcher:..10_ifmatch:in_else:out", "in"),
            ("ranged_input:50_matcher:..10_ifmatch:in_else:out", "out"),
            ("ranged_input:50_matcher:10.._ifmatch:in_else:out", "in"),
            ("ranged_input:5_matcher:1.5..2.5_ifmatch:in_else:out", "out"),
            ("ranged_input:2_matcher:1.5..2.5_ifmatch:in_else:out", "in"),
        ]);
    }

    #[test]
    fn matcherror() {
        check(&[
            (
                ">_input:abc_matcher:5_ifmatch:Y_else:N_matcherror:bad",
                "bad",
            ),
            (
                ">_input:5_matcher:abc_ifmatch:Y_else:N_matcherror:bad",
                "bad",
            ),
            (
                "ranged_input:5_matcher:abc_ifmatch:Y_else:N_matcherror:bad",
                "bad",
            ),
            (
                "ranged_input:5_matcher:5_ifmatch:Y_else:N_matcherror:bad",
                "bad",
            ),
            (
                "ranged_input:5_matcher:.._ifmatch:Y_else:N_matcherror:bad",
                "bad",
            ),
            (
                "ranged_input:x_matcher:1..2_ifmatch:Y_else:N_matcherror:bad_news",
                "bad_news",
            ),
            (
                ">_matcherror:oops_input:x_matcher:5_ifmatch:Y_else:N",
                "oops",
            ),
            (">_input:x_matcher:5_ifmatch:Y_else:N_matcherror:", ""),
        ]);
        // Without matcherror the placeholder is not answered.
        assert_eq!(c(">_input:abc_matcher:5_ifmatch:Y_else:N"), None);
        assert_eq!(c("ranged_input:5_matcher:..10x_ifmatch:Y"), None);
    }

    #[test]
    fn regex_is_refused() {
        for p in [
            "regex_input:abc_matcher:a.c_ifmatch:Y_else:N",
            "matches_input:abc_matcher:a.c_ifmatch:Y_else:N",
            "REGEX_input:abc_matcher:a.c_ifmatch:Y_else:N",
        ] {
            assert_eq!(c(p), None, "{p}");
        }
    }

    #[test]
    fn malformed_input_is_not_answered() {
        for p in [
            "",
            "equals",
            "equals_input:a",
            "equals_matcher:a",
            "equals_input:a_matcher:a_input:b_ifmatch:Y",
            "bogus_input:a_matcher:a_ifmatch:Y_else:N",
            "equals_contains_input:a_matcher:a_ifmatch:Y_else:N",
            "equals_equals_input:a_matcher:a_ifmatch:Y",
            "input_a_matcher_a",
        ] {
            assert_eq!(c(p), None, "{p:?}");
        }
    }

    #[test]
    fn nested_placeholders_work() {
        let r = crate::expansions::util::testing::registry();
        assert_eq!(
            r.resolve_text(
                None,
                None,
                "%changeoutput_>=_input:{math_3*4}_matcher:10_ifmatch:big_else:small%"
            ),
            "big"
        );
        assert_eq!(
            r.resolve_text(
                None,
                None,
                "%changeoutput_equals_input:{string_upper_ab}_matcher:AB_ifmatch:&aok_else:&cno%"
            ),
            "&aok"
        );
    }

    #[test]
    fn garbage_never_panics() {
        let mut state: u64 = 5;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let parts = [
            "input:",
            "matcher:",
            "ifmatch:",
            "else:",
            "matcherror:",
            "equals",
            ">=",
            "ranged",
            "_",
            "..",
            "1",
            "x",
            "",
            "ä",
            ":",
            "ignorecase",
            "regex",
        ];
        for _ in 0..5000 {
            let mut s = String::new();
            for _ in 0..(next() % 10) {
                s.push_str(parts[(next() % parts.len() as u64) as usize]);
                if next() % 2 == 0 {
                    s.push('_');
                }
            }
            let _ = super::answer(&s);
        }
    }
}
