//! `%string_<operation>_<arguments>%`: text operations on characters (not bytes).
//!
//! `_` separates the arguments, so the LAST argument is always the free text and may contain
//! `_`; the arguments before it must not. In those other text arguments (needle, separator,
//! replacement, pad character) `<underscore>` means `_` and `<space>` means a space.

use super::{MAX_OUTPUT_CHARS, alias, args, parse_num, strip_op};
use crate::engine::Context;

expansion!(
    Str,
    "string",
    "Text operations: length, substring, replace, pad, split, search and more.",
    [
        "%string_length_<text>%",
        "%string_substring_<start>_<end>_<text>%",
        "%string_replace_<from>_<to>_<text>%",
        "%string_contains_<needle>_<text>%",
        "%string_starts_with_<prefix>_<text>%",
        "%string_ends_with_<suffix>_<text>%",
        "%string_index_of_<needle>_<text>%",
        "%string_last_index_of_<needle>_<text>%",
        "%string_count_<needle>_<text>%",
        "%string_reverse_<text>%",
        "%string_trim_<text>%",
        "%string_upper_<text>%",
        "%string_lower_<text>%",
        "%string_pad_left_<length>_<char>_<text>%",
        "%string_pad_right_<length>_<char>_<text>%",
        "%string_repeat_<times>_<text>%",
        "%string_split_<separator>_<index>_<text>%"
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
    answer(params, |b| cx.bool_text(b))
}

/// The placeholder's answer for `params`; `yes_no` turns booleans into the configured words.
pub fn answer(params: &str, yes_no: impl Fn(bool) -> String) -> Option<String> {
    if let Some(t) = strip_op(params, "length") {
        return Some(t.chars().count().to_string());
    }
    if let Some(t) = strip_op(params, "reverse") {
        return Some(t.chars().rev().collect());
    }
    if let Some(t) = strip_op(params, "trim") {
        return Some(t.trim().to_owned());
    }
    if let Some(t) = strip_op(params, "upper") {
        return Some(t.to_uppercase());
    }
    if let Some(t) = strip_op(params, "lower") {
        return Some(t.to_lowercase());
    }
    if let Some(t) = strip_op(params, "substring") {
        let (a, text) = args(t, 2)?;
        let start: usize = a[0].trim().parse().ok()?;
        let end: usize = a[1].trim().parse().ok()?;
        let chars: Vec<char> = text.chars().collect();
        let end = end.min(chars.len());
        let start = start.min(end);
        return Some(chars[start..end].iter().collect());
    }
    if let Some(t) = strip_op(params, "replace") {
        let (a, text) = args(t, 2)?;
        let from = alias(a[0]);
        if from.is_empty() {
            return None;
        }
        return bounded(text.replace(&from, &alias(a[1])));
    }
    if let Some(t) = strip_op(params, "contains") {
        let (a, text) = args(t, 1)?;
        return Some(yes_no(text.contains(&alias(a[0]))));
    }
    if let Some(t) = strip_op(params, "starts_with") {
        let (a, text) = args(t, 1)?;
        return Some(yes_no(text.starts_with(&alias(a[0]))));
    }
    if let Some(t) = strip_op(params, "ends_with") {
        let (a, text) = args(t, 1)?;
        return Some(yes_no(text.ends_with(&alias(a[0]))));
    }
    if let Some(t) = strip_op(params, "last_index_of") {
        let (a, text) = args(t, 1)?;
        let needle = alias(a[0]);
        return Some(index(text, text.rfind(&needle)));
    }
    if let Some(t) = strip_op(params, "index_of") {
        let (a, text) = args(t, 1)?;
        let needle = alias(a[0]);
        return Some(index(text, text.find(&needle)));
    }
    if let Some(t) = strip_op(params, "count") {
        let (a, text) = args(t, 1)?;
        let needle = alias(a[0]);
        if needle.is_empty() {
            return None;
        }
        return Some(text.matches(&needle).count().to_string());
    }
    if let Some(t) = strip_op(params, "pad_left") {
        return pad(t, true);
    }
    if let Some(t) = strip_op(params, "pad_right") {
        return pad(t, false);
    }
    if let Some(t) = strip_op(params, "repeat") {
        let (a, text) = args(t, 1)?;
        let times: usize = a[0].trim().parse().ok()?;
        if text.is_empty() {
            return Some(String::new());
        }
        if times.checked_mul(text.chars().count())? > MAX_OUTPUT_CHARS {
            return None;
        }
        return Some(text.repeat(times));
    }
    if let Some(t) = strip_op(params, "split") {
        let (a, text) = args(t, 2)?;
        let sep = alias(a[0]);
        if sep.is_empty() {
            return None;
        }
        let idx: usize = a[1].trim().parse().ok()?;
        return Some(text.split(sep.as_str()).nth(idx).unwrap_or("").to_owned());
    }
    None
}

/// The char index of a byte position, or `-1`.
fn index(text: &str, found: Option<usize>) -> String {
    match found {
        Some(byte) => text[..byte].chars().count().to_string(),
        None => "-1".to_owned(),
    }
}

fn bounded(s: String) -> Option<String> {
    (s.len() <= MAX_OUTPUT_CHARS * 16).then_some(s)
}

/// `pad_left_<length>_<char>_<text>`: fills up to `length` characters. A text that is longer
/// already is kept as it is. The char is one character (or an alias); empty means a space.
fn pad(t: &str, left: bool) -> Option<String> {
    let (a, text) = args(t, 2)?;
    let length = parse_num(a[0])?;
    if length.fract() != 0.0 || !(0.0..=MAX_OUTPUT_CHARS as f64).contains(&length) {
        return None;
    }
    let fill = alias(a[1]);
    let mut fill_chars = fill.chars();
    let c = match (fill_chars.next(), fill_chars.next()) {
        (None, _) => ' ',
        (Some(c), None) => c,
        _ => return None,
    };
    let have = text.chars().count();
    let missing = (length as usize).saturating_sub(have);
    let padding: String = std::iter::repeat_n(c, missing).collect();
    Some(if left {
        format!("{padding}{text}")
    } else {
        format!("{text}{padding}")
    })
}

#[cfg(test)]
mod tests {
    use crate::expansions::util::testing::get;

    fn s(params: &str) -> Option<String> {
        get("string", params)
    }

    fn check(cases: &[(&str, &str)]) {
        for (p, want) in cases {
            assert_eq!(s(p).as_deref(), Some(*want), "{p}");
        }
    }

    fn none(cases: &[&str]) {
        for p in cases {
            assert_eq!(s(p), None, "{p}");
        }
    }

    #[test]
    fn length_reverse_trim_case() {
        check(&[
            ("length_hello", "5"),
            ("length_", "0"),
            ("length_a_b", "3"),
            ("length_äöü€", "4"),
            ("length_😀a", "2"),
            ("reverse_abc", "cba"),
            ("reverse_", ""),
            ("reverse_äb", "bä"),
            ("reverse_a_b", "b_a"),
            ("trim_  hi  ", "hi"),
            ("trim_ ", ""),
            ("trim_a b", "a b"),
            ("upper_abc ä", "ABC Ä"),
            ("lower_ABC Ä", "abc ä"),
            ("upper_", ""),
        ]);
        none(&["bogus_x", "", "lengthx_a", "_a"]);
    }

    #[test]
    fn bare_operation_names_answer_empty_text() {
        // `%string_length%` has no `_` after the name: free text is empty.
        assert_eq!(s("length").as_deref(), Some("0"));
    }

    #[test]
    fn substring() {
        check(&[
            ("substring_0_3_abcdef", "abc"),
            ("substring_2_4_abcdef", "cd"),
            ("substring_0_100_abc", "abc"),
            ("substring_3_1_abcdef", ""),
            ("substring_5_5_abcdef", ""),
            ("substring_100_200_abc", ""),
            ("substring_1_3_äöüß", "öü"),
            ("substring_1_4_a_b_c", "_b_"),
            ("substring_0_0_", ""),
            ("substring_ 1 _ 2 _abc", "b"),
            ("substring_0_1_😀x", "😀"),
        ]);
        none(&[
            "substring_x_1_abc",
            "substring_1_y_abc",
            "substring_-1_2_abc",
            "substring_1_abc",
            "substring_1_2",
            "substring_",
        ]);
    }

    #[test]
    fn replace() {
        check(&[
            ("replace_a_b_banana", "bbnbnb"),
            ("replace_a__banana", "bnn"),
            ("replace_an_X_banana", "bXXa"),
            ("replace_a_b_a_b_c", "b_b_c"),
            ("replace_<underscore>_-_a_b_c", "a-b-c"),
            ("replace_-_<underscore>_a-b", "a_b"),
            ("replace_<space>_<underscore>_a b c", "a_b_c"),
            ("replace_x_y_none", "none"),
            ("replace_ä_ae_Bär", "Baer"),
            ("replace_a_aa_aaa", "aaaaaa"),
        ]);
        none(&["replace__x_abc", "replace_a_b", "replace_a"]);
        none(&["replace_<space>"]);
    }

    #[test]
    fn replace_is_bounded() {
        let big = "a".repeat(5000);
        let long = "b".repeat(2000);
        let p = format!("replace_a_{long}_{big}");
        assert_eq!(s(&p), None);
    }

    #[test]
    fn contains_starts_ends() {
        check(&[
            ("contains_ell_hello", "yes"),
            ("contains_xyz_hello", "no"),
            ("contains_<underscore>_a_b", "yes"),
            ("contains_<space>_a b", "yes"),
            ("contains_a_", "no"),
            ("contains__abc", "yes"),
            ("starts_with_he_hello", "yes"),
            ("starts_with_lo_hello", "no"),
            ("starts_with_a_a_b", "yes"),
            ("ends_with_lo_hello", "yes"),
            ("ends_with_he_hello", "no"),
            ("ends_with_<underscore>b_a_b", "yes"),
            ("contains_A_abc", "no"),
        ]);
        none(&["contains_a", "starts_with_a", "ends_with"]);
    }

    #[test]
    fn index_of_and_count() {
        check(&[
            ("index_of_l_hello", "2"),
            ("index_of_z_hello", "-1"),
            ("index_of_ö_aö", "1"),
            ("index_of_b_a_b_b", "2"),
            ("index_of_<underscore>_a_b", "1"),
            ("index_of__abc", "0"),
            ("last_index_of_l_hello", "3"),
            ("last_index_of_z_hello", "-1"),
            ("last_index_of_ö_äöäö", "3"),
            ("count_a_banana", "3"),
            ("count_an_banana", "2"),
            ("count_aa_aaaa", "2"),
            ("count_x_abc", "0"),
            ("count_<underscore>_a_b_c", "2"),
            ("count_a_", "0"),
        ]);
        none(&["count__abc", "index_of_a", "count_a"]);
    }

    #[test]
    fn padding() {
        check(&[
            ("pad_left_5_0_42", "00042"),
            ("pad_right_5_._ab", "ab..."),
            ("pad_left_2_0_12345", "12345"),
            ("pad_left_0_0_x", "x"),
            ("pad_left_3_<space>_a", "  a"),
            ("pad_left_3__a", "  a"),
            ("pad_right_4_<underscore>_a_b", "a_b_"),
            ("pad_left_3_ä_x", "ääx"),
            ("pad_left_4096_x_", &"x".repeat(4096)),
            ("pad_left_5_0_a_b", "00a_b"),
            ("pad_left_3.0_0_1", "001"),
        ]);
        none(&[
            "pad_left_4097_x_a",
            "pad_left_-1_x_a",
            "pad_left_x_x_a",
            "pad_left_1.5_x_a",
            "pad_left_5_ab_a",
            "pad_left_5_x",
            "pad_right_1e400_x_a",
        ]);
    }

    #[test]
    fn repeat() {
        check(&[
            ("repeat_3_ab", "ababab"),
            ("repeat_0_ab", ""),
            ("repeat_2_a_b", "a_ba_b"),
            ("repeat_1000000_", ""),
            ("repeat_4096_a", &"a".repeat(4096)),
            ("repeat_2_äö", "äöäö"),
            ("repeat_2048_ab", &"ab".repeat(2048)),
        ]);
        none(&[
            "repeat_4097_a",
            "repeat_2049_ab",
            "repeat_-1_a",
            "repeat_x_a",
            "repeat_3",
            "repeat_99999999999999999999_a",
            "repeat_18446744073709551615_ab",
        ]);
    }

    #[test]
    fn split() {
        check(&[
            ("split_,_0_a,b,c", "a"),
            ("split_,_2_a,b,c", "c"),
            ("split_,_3_a,b,c", ""),
            ("split_<space>_1_hello big world", "big"),
            ("split_<underscore>_1_a_b_c", "b"),
            ("split_<underscore>_2_a_b_c", "c"),
            ("split_,_1_a,,c", ""),
            ("split_::_1_a::b", "b"),
            ("split_,_0_", ""),
            ("split_,_0_nocomma", "nocomma"),
            ("split_,_1_nocomma", ""),
            ("split_ö_1_aöb", "b"),
        ]);
        none(&[
            "split__0_abc",
            "split_,_x_abc",
            "split_,_-1_abc",
            "split_,_1",
            "split_,",
        ]);
    }

    #[test]
    fn booleans_follow_the_configured_words() {
        use crate::engine::Registry;
        use crate::settings::Settings;
        use crate::snapshot::Snapshot;
        let mut settings = Settings::default();
        settings.format.true_text = "yep".into();
        settings.format.false_text = "nope".into();
        let r = Registry::new(settings.clone(), Snapshot::new());
        for e in crate::expansions::util::all(&settings, &Snapshot::new()) {
            r.register(e, "t").unwrap();
        }
        assert_eq!(
            r.value("string", "contains_a_abc", None).as_deref(),
            Some("yep")
        );
        assert_eq!(
            r.value("string", "contains_z_abc", None).as_deref(),
            Some("nope")
        );
    }

    #[test]
    fn nested_placeholder_leftovers_are_resolved() {
        let r = crate::expansions::util::testing::registry();
        assert_eq!(
            r.resolve_text(None, None, "%string_upper_{formatter_text_lowercase_ABC}%"),
            "ABC"
        );
        assert_eq!(
            r.value("string", "length_%string_repeat_3_ab%", None)
                .as_deref(),
            Some("6")
        );
    }

    #[test]
    fn garbage_never_panics() {
        let mut state: u64 = 7;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let parts = [
            "length",
            "substring",
            "replace",
            "contains",
            "starts_with",
            "ends_with",
            "index_of",
            "last_index_of",
            "count",
            "reverse",
            "trim",
            "pad_left",
            "pad_right",
            "repeat",
            "split",
            "upper",
            "lower",
            "_",
            "0",
            "1",
            "-1",
            "99999999999999999999",
            "ä",
            "😀",
            "<underscore>",
            "<space>",
            "",
            " ",
            "x",
        ];
        for _ in 0..5000 {
            let mut p = String::new();
            for _ in 0..(next() % 8) {
                p.push_str(parts[(next() % parts.len() as u64) as usize]);
                if next() % 3 != 0 {
                    p.push('_');
                }
            }
            let _ = super::answer(&p, |b| b.to_string());
        }
    }
}
