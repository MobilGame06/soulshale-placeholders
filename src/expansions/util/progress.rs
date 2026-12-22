//! `%progress_...%`: text progress bars and percentages.
//!
//! Forms:
//!
//! * `bar_<value>[_<option>...]` with the options of the PlaceholderAPI `progress` expansion:
//!   `c:<symbol>` completed, `p:<symbol>` progress (the boundary cell), `r:<symbol>` remaining,
//!   `l:<length>`, `m:<max>` and `fullbar:<text>`; extra here: the colour codes `cc:`, `pc:` and
//!   `rc:` (default `&a`, `&e`, `&c`; empty means no colour);
//! * `<current>_<max>[_<length>[_<fill>[_<empty>]]]`, a positional shorthand;
//! * `percent_<value>[_m:<max>]` (`45`), `percentage_<value>[_m:<max>]` (`45%`) and
//!   `fraction_<value>[_m:<max>]` (`0.45`).
//!
//! The bar is built with `&` colour codes; the text API turns them into colours.

use super::{alias, parse_num, strip_op};
use crate::engine::Context;

/// The longest bar in cells.
pub const MAX_LENGTH: usize = 256;

expansion!(
    Progress,
    "progress",
    "Text progress bars and percentages.",
    [
        "%progress_bar_<value>%",
        "%progress_bar_<value>_c:<symbol>_p:<symbol>_r:<symbol>_l:<length>_m:<max>%",
        "%progress_bar_<value>_cc:<codes>_pc:<codes>_rc:<codes>_fullbar:<text>%",
        "%progress_<current>_<max>_<length>_<fill>_<empty>%",
        "%progress_percent_<value>[_m:<max>]%",
        "%progress_percentage_<value>[_m:<max>]%",
        "%progress_fraction_<value>[_m:<max>]%"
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

/// How a bar looks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Style {
    pub completed: String,
    pub progress: String,
    pub remaining: String,
    pub completed_color: String,
    pub progress_color: String,
    pub remaining_color: String,
    pub length: usize,
    pub fullbar: Option<String>,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            completed: "|".into(),
            progress: "|".into(),
            remaining: "|".into(),
            completed_color: "&a".into(),
            progress_color: "&e".into(),
            remaining_color: "&c".into(),
            length: 10,
            fullbar: None,
        }
    }
}

/// The placeholder's answer for `params`.
pub fn answer(params: &str) -> Option<String> {
    if let Some(rest) = strip_op(params, "bar") {
        return bar_form(rest);
    }
    if let Some(rest) = strip_op(params, "percentage") {
        return ratio(rest).map(|f| format!("{}%", percent(f)));
    }
    if let Some(rest) = strip_op(params, "percent") {
        return ratio(rest).map(percent);
    }
    if let Some(rest) = strip_op(params, "fraction") {
        let f = ratio(rest)?;
        return Some(crate::engine::format::trim_zeros(
            &crate::engine::format::number(f, 4, false),
        ));
    }
    positional(params)
}

fn percent(fraction: f64) -> String {
    crate::engine::format::number((fraction * 100.0).round(), 0, false)
}

/// `<value>[_m:<max>]` as `value / max` (not clamped).
fn ratio(rest: &str) -> Option<f64> {
    let (value, max) = match rest.split_once('_') {
        Some((v, tail)) => (v, Some(tail.strip_prefix("m:")?)),
        None => (rest, None),
    };
    let max = match max {
        Some(m) => parse_num(m)?,
        None => 100.0,
    };
    let value = parse_num(value)?;
    if max <= 0.0 {
        return None;
    }
    Some(value / max)
}

fn bar_form(rest: &str) -> Option<String> {
    let mut tokens = rest.split('_');
    let value = parse_num(tokens.next()?)?;
    let mut style = Style::default();
    let mut max = 100.0;
    for token in tokens {
        let (key, val) = token.split_once(':')?;
        let val = alias(val);
        match key.to_ascii_lowercase().as_str() {
            "c" => style.completed = symbol(&val)?,
            "p" => style.progress = symbol(&val)?,
            "r" => style.remaining = symbol(&val)?,
            "cc" => style.completed_color = val,
            "pc" => style.progress_color = val,
            "rc" => style.remaining_color = val,
            "l" => style.length = length(&val)?,
            "m" => max = parse_num(&val)?,
            "fullbar" => style.fullbar = Some(val),
            _ => return None,
        }
    }
    if max <= 0.0 {
        return None;
    }
    Some(bar(value / max, &style))
}

/// `<current>_<max>[_<length>[_<fill>[_<empty>]]]`.
fn positional(params: &str) -> Option<String> {
    let parts: Vec<&str> = params.split('_').collect();
    if !(2..=5).contains(&parts.len()) {
        return None;
    }
    let value = parse_num(parts[0])?;
    let max = parse_num(parts[1])?;
    if max <= 0.0 {
        return None;
    }
    let mut style = Style::default();
    if let Some(l) = parts.get(2) {
        style.length = length(l)?;
    }
    if let Some(fill) = parts.get(3) {
        let s = symbol(&alias(fill))?;
        style.completed = s.clone();
        style.progress = s;
    }
    if let Some(empty) = parts.get(4) {
        style.remaining = symbol(&alias(empty))?;
    }
    Some(bar(value / max, &style))
}

fn symbol(text: &str) -> Option<String> {
    (!text.is_empty() && text.chars().count() <= 8).then(|| text.to_owned())
}

fn length(text: &str) -> Option<usize> {
    let n: usize = text.trim().parse().ok()?;
    (1..=MAX_LENGTH).contains(&n).then_some(n)
}

/// Builds a bar for `fraction` (clamped to 0..=1): completed cells, one progress cell where the
/// fraction falls inside a cell, then remaining cells. A full bar shows `fullbar` if set.
pub fn bar(fraction: f64, style: &Style) -> String {
    let fraction = if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    };
    if fraction >= 1.0
        && let Some(text) = &style.fullbar
    {
        return text.clone();
    }
    let raw = fraction * style.length as f64;
    let completed = ((raw + 1e-9).floor() as usize).min(style.length);
    let partial = completed < style.length && raw - completed as f64 > 1e-9;
    let remaining = style.length - completed - usize::from(partial);
    let mut out = String::new();
    let mut segment = |color: &str, symbol: &str, count: usize| {
        if count > 0 {
            out.push_str(color);
            out.push_str(&symbol.repeat(count));
        }
    };
    segment(&style.completed_color, &style.completed, completed);
    segment(&style.progress_color, &style.progress, usize::from(partial));
    segment(&style.remaining_color, &style.remaining, remaining);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expansions::util::testing::get;

    fn p(params: &str) -> Option<String> {
        get("progress", params)
    }

    fn check(cases: &[(&str, &str)]) {
        for (q, want) in cases {
            assert_eq!(p(q).as_deref(), Some(*want), "{q}");
        }
    }

    #[test]
    fn default_bar() {
        check(&[
            ("bar_0", "&c||||||||||"),
            ("bar_100", "&a||||||||||"),
            ("bar_50", "&a|||||&c|||||"),
            ("bar_55", "&a|||||&e|&c||||"),
            ("bar_5", "&e|&c|||||||||"),
            ("bar_99", "&a|||||||||&e|"),
            ("bar_150", "&a||||||||||"),
            ("bar_-20", "&c||||||||||"),
            ("bar_10", "&a|&c|||||||||"),
        ]);
    }

    #[test]
    fn options() {
        check(&[
            ("bar_5_m:10_l:4", "&a||&c||"),
            ("bar_5_l:10_m:10", "&a|||||&c|||||"),
            ("bar_3_c:#_r:-_l:6_m:6", "&a###&c---"),
            ("bar_3_c:#_p:>_r:-_l:6_m:12", "&a#&e>&c----"),
        ]);
    }

    #[test]
    fn options_without_colors() {
        assert_eq!(p("bar_50_cc:_pc:_rc:_l:4").as_deref(), Some("||||"));
        assert_eq!(
            p("bar_50_cc:&b_rc:&7_c:=_r:._l:4").as_deref(),
            Some("&b==&7..")
        );
    }

    #[test]
    fn fullbar_text_replaces_a_full_bar_only() {
        assert_eq!(p("bar_100_fullbar:DONE").as_deref(), Some("DONE"));
        assert_eq!(p("bar_200_fullbar:DONE").as_deref(), Some("DONE"));
        assert_eq!(p("bar_99_fullbar:DONE_l:2").as_deref(), Some("&a|&e|"));
        assert_eq!(p("bar_10_m:10_fullbar:<space>OK").as_deref(), Some(" OK"));
    }

    #[test]
    fn symbols_may_use_the_underscore_alias() {
        assert_eq!(p("bar_100_c:<underscore>_l:3").as_deref(), Some("&a___"));
    }

    #[test]
    fn positional_form() {
        check(&[
            ("50_100", "&a|||||&c|||||"),
            ("50_100_4", "&a||&c||"),
            ("50_100_4_#", "&a##&c||"),
            ("50_100_4_#_-", "&a##&c--"),
            ("1_4_4_#_-", "&a#&c---"),
            ("0_4_4_#_-", "&c----"),
            ("4_4_4_#_-", "&a####"),
            ("5_0.5_2_x_y", "&axx"),
        ]);
        assert_eq!(p("2_4_4_<underscore>_.").as_deref(), Some("&a__&c.."));
    }

    #[test]
    fn percentages() {
        check(&[
            ("percent_45", "45"),
            ("percent_45.6", "46"),
            ("percent_1_m:3", "33"),
            ("percent_0", "0"),
            ("percent_250", "250"),
            ("percent_-10", "-10"),
            ("percentage_45", "45%"),
            ("percentage_1_m:8", "13%"),
            ("fraction_45", "0.45"),
            ("fraction_1_m:3", "0.3333"),
            ("fraction_100", "1"),
            ("fraction_0", "0"),
        ]);
    }

    #[test]
    fn malformed_input_is_not_answered() {
        for q in [
            "",
            "bar",
            "bar_",
            "bar_x",
            "bar_5_m:0",
            "bar_5_m:-1",
            "bar_5_m:x",
            "bar_5_l:0",
            "bar_5_l:257",
            "bar_5_l:x",
            "bar_5_bogus",
            "bar_5_z:1",
            "bar_5_c:",
            "bar_5_c:123456789",
            "percent_x",
            "percent_5_junk",
            "percent_5_m:0",
            "percent_5_m:x",
            "percentage_",
            "fraction_x",
            "5",
            "5_x",
            "x_5",
            "5_0",
            "5_-5",
            "5_10_0",
            "5_10_300",
            "5_10_4_",
            "5_10_4_#_",
            "1_2_3_4_5_6",
            "nan_5",
            "bar_nan",
            "bar_inf",
        ] {
            assert_eq!(p(q), None, "{q:?}");
        }
    }

    #[test]
    fn bar_never_exceeds_its_length() {
        let style = Style {
            length: 7,
            ..Style::default()
        };
        for i in 0..=1000 {
            let f = f64::from(i) / 1000.0;
            let out = bar(f, &style);
            let cells = out.matches('|').count();
            assert_eq!(cells, 7, "{f}: {out}");
        }
        assert_eq!(bar(f64::NAN, &style).matches('|').count(), 7);
        assert_eq!(bar(f64::INFINITY, &style), "&a|||||||");
        assert_eq!(bar(f64::NEG_INFINITY, &style), "&c|||||||");
    }

    #[test]
    fn nested_values_resolve() {
        let r = crate::expansions::util::testing::registry();
        assert_eq!(
            r.resolve_text(None, None, "%progress_bar_{math_25*2}_l:4%"),
            "&a||&c||"
        );
    }
}
