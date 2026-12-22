//! `%formatter_...%`: numbers, durations and text.
//!
//! The names follow the PlaceholderAPI `formatter` expansion (`number_format`, `number_from`,
//! `number_round`, `number_shorten`, `number_time`, `text_*`); `time`, `clock`, `roman` and
//! `ordinal` are additions. See `docs/ref/util.md` for every form.

use super::{
    MAX_OUTPUT_CHARS, Rounding, args, parse_num, parse_precision_mode, round_to, strip_op,
};
use crate::engine::{Context, format};

expansion!(
    Formatter,
    "formatter",
    "Formats numbers, durations and text.",
    [
        "%formatter_number_format_<number>%",
        "%formatter_number_format_<locale>:<pattern>_<number>%",
        "%formatter_number_from:<unit>_to:<unit>_<number>%",
        "%formatter_number_round_<number>%",
        "%formatter_number_round_<precision>[:<rounding>]_<number>%",
        "%formatter_number_shorten_<number>%",
        "%formatter_number_shorten_<precision|rounding>_<number>%",
        "%formatter_number_time_<number>%",
        "%formatter_number_time_<unit>_<number>%",
        "%formatter_time_<seconds>%",
        "%formatter_clock_<seconds>%",
        "%formatter_roman_<number>%",
        "%formatter_ordinal_<number>%",
        "%formatter_text_capitalize_[option_]<text>%",
        "%formatter_text_title_<text>%",
        "%formatter_text_length_<text>%",
        "%formatter_text_lowercase_<text>%",
        "%formatter_text_uppercase_<text>%",
        "%formatter_text_replace_<target>_<replacement>_<text>%",
        "%formatter_text_substring_<start>[:<end>]_<text>%"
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

/// The placeholder's answer for `params`.
pub fn answer(params: &str) -> Option<String> {
    if let Some(rest) = strip_op(params, "number") {
        return number_op(rest);
    }
    if let Some(rest) = strip_op(params, "text") {
        return text_op(rest);
    }
    if let Some(rest) = strip_op(params, "time") {
        return time_value(rest);
    }
    if let Some(rest) = strip_op(params, "clock") {
        return Some(format::clock(seconds_of(rest, "seconds")?));
    }
    if let Some(rest) = strip_op(params, "roman") {
        return roman(parse_int(rest)?);
    }
    if let Some(rest) = strip_op(params, "ordinal") {
        return Some(ordinal(parse_int(rest)?));
    }
    None
}

fn parse_int(text: &str) -> Option<i64> {
    let v = parse_num(text)?;
    (v.fract() == 0.0 && v.abs() < 9e15).then_some(v as i64)
}

// Numbers.

fn number_op(rest: &str) -> Option<String> {
    if let Some(r) = strip_op(rest, "format") {
        return number_format(r);
    }
    if let Some(r) = rest.strip_prefix("from:") {
        return number_from(r);
    }
    if let Some(r) = strip_op(rest, "round") {
        return number_round(r);
    }
    if let Some(r) = strip_op(rest, "shorten") {
        return number_shorten(r);
    }
    if let Some(r) = strip_op(rest, "time") {
        return time_value(r);
    }
    None
}

fn number_format(rest: &str) -> Option<String> {
    let (options, number) = match rest.split_once('_') {
        Some((head, tail)) if head.contains(':') => (Some(head), tail),
        _ => (None, rest),
    };
    let v = parse_num(number)?;
    let (locale, pattern) = match options {
        Some(o) => o.split_once(':')?,
        None => ("", ""),
    };
    let pattern = if pattern.is_empty() {
        "#,##0.##"
    } else {
        pattern
    };
    decimal_format(v, pattern, locale)
}

/// The separators of a locale: `(group, decimal)`.
fn separators(locale: &str) -> (&'static str, &'static str) {
    let lang = locale
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match lang.as_str() {
        "de" | "es" | "it" | "nl" | "pt" | "tr" | "da" | "id" | "el" => (".", ","),
        "fr" | "ru" | "pl" | "cs" | "sv" | "fi" | "nb" | "no" | "sk" | "hu" | "bg" => {
            ("\u{a0}", ",")
        }
        _ => (",", "."),
    }
}

/// A subset of Java's `DecimalFormat`: the characters `#`, `0`, `,` and `.`. Rounds half even.
pub fn decimal_format(v: f64, pattern: &str, locale: &str) -> Option<String> {
    if pattern.len() > 32 || !pattern.chars().all(|c| matches!(c, '#' | '0' | ',' | '.')) {
        return None;
    }
    let (int_pat, frac_pat) = match pattern.split_once('.') {
        Some((i, f)) if !f.contains(['.', ',']) => (i, f),
        Some(_) => return None,
        None => (pattern, ""),
    };
    let group = int_pat.contains(',');
    let min_int = int_pat.chars().filter(|&c| c == '0').count();
    let min_frac = frac_pat.chars().filter(|&c| c == '0').count();
    let max_frac = frac_pat.len();
    let (group_sep, decimal_sep) = separators(locale);

    let rounded = round_to(v, max_frac, Rounding::HalfEven);
    let text = format::number(rounded.abs(), max_frac, false);
    let (int, frac) = text.split_once('.').unwrap_or((text.as_str(), ""));
    let mut frac = frac.to_owned();
    while frac.len() > min_frac && frac.ends_with('0') {
        frac.pop();
    }
    let mut int = int.to_owned();
    while int.len() < min_int.max(1) {
        int.insert(0, '0');
    }
    let mut out = String::new();
    if rounded < 0.0 {
        out.push('-');
    }
    for (i, d) in int.chars().enumerate() {
        if group && i > 0 && (int.len() - i) % 3 == 0 {
            out.push_str(group_sep);
        }
        out.push(d);
    }
    if !frac.is_empty() {
        out.push_str(decimal_sep);
        out.push_str(&frac);
    }
    Some(out)
}

/// A time unit in nanoseconds.
fn unit_nanos(name: &str) -> Option<f64> {
    let lower = name.to_ascii_lowercase();
    let n = match lower.strip_suffix('s') {
        Some(singular) if lower.len() > 2 => singular,
        _ => lower.as_str(),
    };
    Some(match n {
        "nanosecond" | "ns" => 1.0,
        "microsecond" | "us" => 1e3,
        "millisecond" | "ms" => 1e6,
        "second" | "sec" | "s" => 1e9,
        "minute" | "min" => 6e10,
        "hour" | "h" => 3.6e12,
        "day" | "d" => 8.64e13,
        "week" | "w" => 6.048e14,
        "tick" => 5e7,
        _ => return None,
    })
}

fn number_from(rest: &str) -> Option<String> {
    let (from, rest) = rest.split_once('_')?;
    let (to, number) = rest.split_once('_')?;
    let to = to.strip_prefix("to:")?;
    let v = parse_num(number)?;
    let converted = (v * unit_nanos(from)? / unit_nanos(to)?).trunc();
    if !converted.is_finite() {
        return None;
    }
    Some(format::number(converted, 0, false))
}

fn number_round(rest: &str) -> Option<String> {
    if let Some((head, number)) = rest.split_once('_')
        && let Some((p, m)) = parse_precision_mode(head)
    {
        let v = parse_num(number)?;
        let p = p.unwrap_or(0);
        return Some(format::number(
            round_to(v, p, m.unwrap_or(Rounding::HalfUp)),
            p,
            false,
        ));
    }
    let v = parse_num(rest)?;
    Some(format::number(round_to(v, 0, Rounding::HalfUp), 0, false))
}

const SUFFIXES: [&str; 6] = ["", "k", "m", "b", "t", "q"];

fn number_shorten(rest: &str) -> Option<String> {
    let mut precision = 1;
    let mut mode = Rounding::HalfUp;
    let mut number = rest;
    if let Some((head, tail)) = rest.split_once('_') {
        if let Some(m) = Rounding::parse(head) {
            mode = m;
            number = tail;
        } else if let Some((p, m)) = parse_precision_mode(head) {
            precision = p.unwrap_or(1);
            mode = m.unwrap_or(Rounding::HalfUp);
            number = tail;
        }
    }
    Some(shorten(parse_num(number)?, precision, mode))
}

/// `1234` to `1.2k`, `2500000` to `2.5m`; suffixes `k m b t q` (thousand to quadrillion).
pub fn shorten(v: f64, precision: usize, mode: Rounding) -> String {
    let sign = if v < 0.0 { "-" } else { "" };
    let mut a = v.abs();
    let mut idx = 0;
    while a >= 1000.0 && idx < SUFFIXES.len() - 1 {
        a /= 1000.0;
        idx += 1;
    }
    let mut r = round_to(a, precision, mode);
    // 999.96k rounds to 1000k: move up one suffix.
    if r >= 1000.0 && idx < SUFFIXES.len() - 1 {
        r = round_to(r / 1000.0, precision, mode);
        idx += 1;
    }
    let text = format::trim_zeros(&format::number(r, precision, false));
    if text == "0" {
        return text;
    }
    format!("{sign}{text}{}", SUFFIXES[idx])
}

fn seconds_of(rest: &str, default_unit: &str) -> Option<i64> {
    let (unit, number) = match rest.split_once('_') {
        Some((head, tail)) if unit_nanos(head).is_some() => (head, tail),
        _ => (default_unit, rest),
    };
    let v = parse_num(number)?;
    let secs = (v * unit_nanos(unit)? / 1e9).trunc();
    secs.is_finite().then_some(secs as i64)
}

fn time_value(rest: &str) -> Option<String> {
    Some(format::duration(seconds_of(rest, "seconds")?, 0))
}

/// `1..=3999` as a Roman numeral.
pub fn roman(n: i64) -> Option<String> {
    if !(1..=3999).contains(&n) {
        return None;
    }
    const TABLE: [(i64, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut n = n;
    let mut out = String::new();
    for (value, symbol) in TABLE {
        while n >= value {
            out.push_str(symbol);
            n -= value;
        }
    }
    Some(out)
}

/// `1` to `1st`, `12` to `12th`.
pub fn ordinal(n: i64) -> String {
    let m100 = n.unsigned_abs() % 100;
    let suffix = match (m100 % 10, m100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

// Text.

fn text_op(rest: &str) -> Option<String> {
    if let Some(t) = strip_op(rest, "uppercase") {
        return Some(t.to_uppercase());
    }
    if let Some(t) = strip_op(rest, "lowercase") {
        return Some(t.to_lowercase());
    }
    if let Some(t) = strip_op(rest, "length") {
        return Some(t.chars().count().to_string());
    }
    if let Some(t) = strip_op(rest, "title") {
        return Some(capitalize(t, Cap::Fully));
    }
    if let Some(t) = strip_op(rest, "capitalize") {
        let (mode, text) = match t.split_once('_') {
            Some(("first", tail)) => (Cap::First, tail),
            Some(("words" | "all", tail)) => (Cap::Words, tail),
            Some(("fully" | "title", tail)) => (Cap::Fully, tail),
            _ => (Cap::First, t),
        };
        return Some(capitalize(text, mode));
    }
    if let Some(t) = strip_op(rest, "replace") {
        let (a, text) = args(t, 2)?;
        if a[0].is_empty() {
            return None;
        }
        return cap(text.replace(a[0], a[1]));
    }
    if let Some(t) = strip_op(rest, "substring") {
        let (a, text) = args(t, 1)?;
        let (start, end) = match a[0].split_once(':') {
            Some((s, e)) => (s, e),
            None => (a[0], ""),
        };
        let start: usize = if start.is_empty() {
            0
        } else {
            start.parse().ok()?
        };
        let end: Option<usize> = if end.is_empty() {
            None
        } else {
            Some(end.parse().ok()?)
        };
        let chars: Vec<char> = text.chars().collect();
        let end = end.unwrap_or(chars.len()).min(chars.len());
        let start = start.min(end);
        return Some(chars[start..end].iter().collect());
    }
    None
}

fn cap(s: String) -> Option<String> {
    (s.chars().count() <= MAX_OUTPUT_CHARS * 16).then_some(s)
}

#[derive(Clone, Copy)]
enum Cap {
    First,
    Words,
    Fully,
}

fn capitalize(text: &str, mode: Cap) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at_start = true;
    let mut first_done = false;
    for c in text.chars() {
        let boundary = c.is_whitespace() || c == '-';
        let capitalise = match mode {
            Cap::First => at_start && !first_done,
            Cap::Words | Cap::Fully => at_start,
        };
        if capitalise && !boundary {
            out.extend(c.to_uppercase());
            first_done = true;
            at_start = false;
        } else if matches!(mode, Cap::Fully) {
            out.extend(c.to_lowercase());
            at_start = boundary;
        } else {
            out.push(c);
            at_start = boundary;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::expansions::util::testing::get;

    fn f(params: &str) -> Option<String> {
        get("formatter", params)
    }

    fn check(cases: &[(&str, &str)]) {
        for (p, want) in cases {
            assert_eq!(f(p).as_deref(), Some(*want), "{p}");
        }
    }

    #[test]
    fn number_format_default() {
        check(&[
            ("number_format_1234567.891", "1,234,567.89"),
            ("number_format_1234567", "1,234,567"),
            ("number_format_0", "0"),
            ("number_format_-1234.5", "-1,234.5"),
            ("number_format_999", "999"),
            ("number_format_1000", "1,000"),
            ("number_format_0.005", "0"),
            ("number_format_0.015", "0.02"),
            ("number_format_-0.001", "0"),
            ("number_format_12.30", "12.3"),
            ("number_format_1e3", "1,000"),
        ]);
    }

    #[test]
    fn number_format_patterns_and_locales() {
        check(&[
            ("number_format_en:#,##0.00_1234.5", "1,234.50"),
            ("number_format_:#,##0.00_1234.5", "1,234.50"),
            ("number_format_de:#,##0.00_1234567.891", "1.234.567,89"),
            ("number_format_de-DE:#,##0.0_1234.56", "1.234,6"),
            ("number_format_fr:#,##0.00_1234.5", "1\u{a0}234,50"),
            ("number_format_xx:#,##0.00_1234.5", "1,234.50"),
            ("number_format_en:0.0_3", "3.0"),
            ("number_format_en:0.##_3.14159", "3.14"),
            ("number_format_en:#.##_0.5", "0.5"),
            ("number_format_en:000_7", "007"),
            ("number_format_en:#,###_1234567.6", "1,234,568"),
            ("number_format_en:0_2.5", "2"),
            ("number_format_en:0_3.5", "4"),
            ("number_format_en:0.0_-2.25", "-2.2"),
            ("number_format_en:0_-0.4", "0"),
        ]);
        for bad in [
            "number_format_en:abc_1",
            "number_format_en:0.0.0_1",
            "number_format_en:0,0.0,0_1",
            "number_format_x",
            "number_format_",
            "number_format_nan",
            "number_format_en:#,##0.00_x",
        ] {
            assert_eq!(f(bad), None, "{bad}");
        }
    }

    #[test]
    fn number_from_to() {
        check(&[
            ("number_from:seconds_to:minutes_120", "2"),
            ("number_from:seconds_to:minutes_119", "1"),
            ("number_from:hours_to:seconds_2", "7200"),
            ("number_from:days_to:hours_1", "24"),
            ("number_from:ticks_to:seconds_100", "5"),
            ("number_from:milliseconds_to:seconds_1500", "1"),
            ("number_from:minutes_to:days_2880", "2"),
            ("number_from:SECONDS_to:MINUTES_60", "1"),
            ("number_from:second_to:minute_60", "1"),
            ("number_from:seconds_to:seconds_5", "5"),
            ("number_from:seconds_to:minutes_-90", "-1"),
            ("number_from:weeks_to:days_2", "14"),
        ]);
        for bad in [
            "number_from:seconds_to:parsecs_5",
            "number_from:seconds_to:minutes_x",
            "number_from:seconds_minutes_5",
            "number_from:seconds_to:minutes",
            "number_from:bogus_to:minutes_5",
            "number_from:seconds_to:minutes_1e400",
        ] {
            assert_eq!(f(bad), None, "{bad}");
        }
    }

    #[test]
    fn number_round() {
        check(&[
            ("number_round_2.5", "3"),
            ("number_round_2.4", "2"),
            ("number_round_-2.5", "-3"),
            ("number_round_2_3.14159", "3.14"),
            ("number_round_2_3", "3.00"),
            ("number_round_0_7.5", "8"),
            ("number_round_1:down_9.99", "9.9"),
            ("number_round_2:up_1.001", "1.01"),
            ("number_round_:floor_2.9", "2"),
            ("number_round_0:halfeven_2.5", "2"),
            ("number_round_1e3", "1000"),
        ]);
        assert_eq!(f("number_round_x"), None);
        assert_eq!(f("number_round_2_x"), None);
        assert_eq!(f("number_round_"), None);
    }

    #[test]
    fn number_shorten() {
        check(&[
            ("number_shorten_999", "999"),
            ("number_shorten_1000", "1k"),
            ("number_shorten_1234", "1.2k"),
            ("number_shorten_1250", "1.3k"),
            ("number_shorten_15500", "15.5k"),
            ("number_shorten_999999", "1m"),
            ("number_shorten_999949", "999.9k"),
            ("number_shorten_2500000", "2.5m"),
            ("number_shorten_1000000000", "1b"),
            ("number_shorten_3400000000000", "3.4t"),
            ("number_shorten_1000000000000000", "1q"),
            ("number_shorten_1e21", "1000000q"),
            ("number_shorten_-1500", "-1.5k"),
            ("number_shorten_0", "0"),
            ("number_shorten_0.5", "0.5"),
            ("number_shorten_12.34", "12.3"),
            ("number_shorten_2_1234", "1.23k"),
            ("number_shorten_0_1500", "2k"),
            ("number_shorten_down_1999", "1.9k"),
            ("number_shorten_up_1001", "1.1k"),
            ("number_shorten_1:floor_1999", "1.9k"),
        ]);
        assert_eq!(f("number_shorten_x"), None);
        assert_eq!(f("number_shorten_down_x"), None);
    }

    #[test]
    fn times() {
        check(&[
            ("time_0", "0s"),
            ("time_59", "59s"),
            ("time_60", "1m"),
            ("time_3661", "1h 1m 1s"),
            ("time_90061", "1d 1h 1m 1s"),
            ("time_-90", "-1m 30s"),
            ("time_1.9", "1s"),
            ("time_minutes_2", "2m"),
            ("time_ticks_1200", "1m"),
            ("time_milliseconds_61000", "1m 1s"),
            ("time_hours_1", "1h"),
            ("number_time_3600", "1h"),
            ("number_time_days_1", "1d"),
            ("clock_0", "00:00"),
            ("clock_75", "01:15"),
            ("clock_3725", "1:02:05"),
            ("clock_minutes_2", "02:00"),
        ]);
        for bad in ["time_x", "time_", "time_minutes_x", "clock_x", "time_1e400"] {
            assert_eq!(f(bad), None, "{bad}");
        }
        // A huge value saturates instead of panicking.
        assert!(f("time_1e30").is_some());
    }

    #[test]
    fn roman_and_ordinal() {
        check(&[
            ("roman_1", "I"),
            ("roman_4", "IV"),
            ("roman_9", "IX"),
            ("roman_14", "XIV"),
            ("roman_40", "XL"),
            ("roman_90", "XC"),
            ("roman_400", "CD"),
            ("roman_1994", "MCMXCIV"),
            ("roman_2024", "MMXXIV"),
            ("roman_3999", "MMMCMXCIX"),
            ("roman_3.0", "III"),
            ("ordinal_1", "1st"),
            ("ordinal_2", "2nd"),
            ("ordinal_3", "3rd"),
            ("ordinal_4", "4th"),
            ("ordinal_11", "11th"),
            ("ordinal_12", "12th"),
            ("ordinal_13", "13th"),
            ("ordinal_21", "21st"),
            ("ordinal_101", "101st"),
            ("ordinal_111", "111th"),
            ("ordinal_0", "0th"),
            ("ordinal_-2", "-2nd"),
        ]);
        for bad in [
            "roman_0",
            "roman_4000",
            "roman_-1",
            "roman_1.5",
            "roman_x",
            "roman_",
            "ordinal_1.5",
        ] {
            assert_eq!(f(bad), None, "{bad}");
        }
    }

    #[test]
    fn text_case_and_length() {
        check(&[
            ("text_uppercase_hello World", "HELLO WORLD"),
            ("text_lowercase_HeLLo", "hello"),
            ("text_uppercase_straße", "STRASSE"),
            ("text_length_hello", "5"),
            ("text_length_", "0"),
            ("text_length_a_b_c", "5"),
            ("text_length_äöü", "3"),
            ("text_capitalize_hello world", "Hello world"),
            ("text_capitalize_first_hello world", "Hello world"),
            ("text_capitalize_words_hello big world", "Hello Big World"),
            ("text_capitalize_all_hello big", "Hello Big"),
            ("text_capitalize_fully_hELLO wORLD", "Hello World"),
            ("text_capitalize_HELLO", "HELLO"),
            ("text_capitalize_", ""),
            (
                "text_capitalize_words_hello-world foo_bar",
                "Hello-World Foo_bar",
            ),
            ("text_title_the quick BROWN fox", "The Quick Brown Fox"),
            ("text_capitalize_  hello", "  Hello"),
            ("text_capitalize_words_a_b", "A_b"),
        ]);
    }

    #[test]
    fn text_replace_and_substring() {
        check(&[
            ("text_replace_a_b_banana", "bbnbnb"),
            ("text_replace_a__banana", "bnn"),
            ("text_replace_an_AN_banana", "bANANa"),
            ("text_replace_a_b_ba_na_na", "bb_nb_nb"),
            ("text_replace_x_y_none", "none"),
            ("text_replace_ _-_a b c", "a-b-c"),
            ("text_substring_0:3_abcdef", "abc"),
            ("text_substring_2_abcdef", "cdef"),
            ("text_substring_2:_abcdef", "cdef"),
            ("text_substring_:2_abcdef", "ab"),
            ("text_substring_1:100_abc", "bc"),
            ("text_substring_5:2_abcdef", ""),
            ("text_substring_100_abc", ""),
            ("text_substring_1:3_a_b_c", "_b"),
            ("text_substring_1:3_äöüß", "öü"),
            ("text_substring_0_", ""),
        ]);
        for bad in [
            "text_replace__b_x",
            "text_replace_a_b",
            "text_replace_a",
            "text_substring_x_abc",
            "text_substring_-1_abc",
            "text_substring_1:y_abc",
            "text_substring_abc",
        ] {
            assert_eq!(f(bad), None, "{bad}");
        }
    }

    #[test]
    fn unknown_forms_are_not_answered() {
        for p in [
            "",
            "number",
            "number_",
            "number_bogus_1",
            "text_bogus_x",
            "text",
            "bogus",
            "numberx_1",
            "romanx_1",
        ] {
            assert_eq!(f(p), None, "{p:?}");
        }
    }

    #[test]
    fn nested_percent_in_params_is_resolved() {
        let r = crate::expansions::util::testing::registry();
        assert_eq!(
            r.resolve_text(None, None, "%formatter_number_format_{math_1000*2}%"),
            "2,000"
        );
        assert_eq!(
            r.value("formatter", "text_uppercase_%string_reverse_abc%", None)
                .as_deref(),
            Some("CBA")
        );
    }

    #[test]
    fn garbage_never_panics() {
        let mut state: u64 = 99;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let parts = [
            "number",
            "format",
            "from:",
            "to:",
            "round",
            "shorten",
            "time",
            "clock",
            "roman",
            "text",
            "substring",
            "replace",
            "capitalize",
            "_",
            ":",
            "1",
            "-1",
            "1e999",
            "99999999999",
            "1e308",
            "en",
            "#,##0.00",
            ".",
            "x",
            "",
            "ä",
            "nan",
            "inf",
        ];
        for _ in 0..5000 {
            let mut s = String::new();
            for _ in 0..(next() % 8) {
                s.push_str(parts[(next() % parts.len() as u64) as usize]);
                if next() % 2 == 0 {
                    s.push('_');
                }
            }
            let _ = super::answer(&s);
        }
    }
}
