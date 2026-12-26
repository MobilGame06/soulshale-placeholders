//! Formatting helpers: colour codes, numbers, durations, dates and booleans.
//!
//! Everything is pure and uses only `std`.

/// What to do with legacy colour codes (`&a`, `&#ff8800`, `§a`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorMode {
    /// Leave the text as it is.
    Keep,
    /// Remove the codes.
    Strip,
    /// Turn `&` codes into `§` codes (what a legacy text expects).
    Section,
}

fn is_code_char(c: char) -> bool {
    matches!(c, '0'..='9' | 'a'..='f' | 'A'..='F' | 'k'..='o' | 'K'..='O' | 'r' | 'R' | 'x' | 'X')
}

/// Reads `#RRGGBB` at the start of `chars`; returns the six digits.
fn hex_color(chars: &[char]) -> Option<[char; 6]> {
    if chars.len() >= 7 && chars[0] == '#' && chars[1..7].iter().all(char::is_ascii_hexdigit) {
        Some([chars[1], chars[2], chars[3], chars[4], chars[5], chars[6]])
    } else {
        None
    }
}

/// Applies a [`ColorMode`] to a text.
///
/// `&&` is a literal `&` in `Section` mode and stays `&&` otherwise only when it is not
/// followed by a code. `&` followed by a non-code character is text. `&#rrggbb` becomes
/// `§x§r§r§g§g§b§b`.
pub fn colors(text: &str, mode: ColorMode) -> String {
    if mode == ColorMode::Keep {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '&' || c == '§' {
            if let Some(hex) = hex_color(&chars[i + 1..]) {
                if mode == ColorMode::Section {
                    out.push_str("§x");
                    for d in hex {
                        out.push('§');
                        out.push(d.to_ascii_lowercase());
                    }
                }
                i += 8;
                continue;
            }
            if c == '&'
                && mode == ColorMode::Section
                && chars.get(i + 1) == Some(&'&')
                && chars.get(i + 2).is_some_and(|&n| is_code_char(n))
            {
                out.push('&');
                i += 2;
                continue;
            }
            if let Some(&next) = chars.get(i + 1)
                && is_code_char(next)
            {
                if mode == ColorMode::Section {
                    out.push('§');
                    out.push(next.to_ascii_lowercase());
                }
                i += 2;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `&` codes to `§` codes.
pub fn colorize(text: &str) -> String {
    colors(text, ColorMode::Section)
}

/// Removes `&` and `§` codes.
pub fn strip_colors(text: &str) -> String {
    colors(text, ColorMode::Strip)
}

/// Formats a number with `decimals` fractional digits, optionally with `,` between groups of
/// three integer digits. NaN and infinities print as `NaN`, `Infinity` and `-Infinity`.
/// `-0` prints as `0`.
pub fn number(value: f64, decimals: usize, group: bool) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    let decimals = decimals.min(15);
    let mut text = format!("{value:.decimals$}");
    if text.starts_with('-') && text[1..].bytes().all(|b| b == b'0' || b == b'.') {
        text.remove(0);
    }
    if !group {
        return text;
    }
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text.as_str()),
    };
    let (int, frac) = rest
        .split_once('.')
        .map_or((rest, None), |(i, f)| (i, Some(f)));
    let mut out = String::from(sign);
    for (i, digit) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if let Some(frac) = frac {
        out.push('.');
        out.push_str(frac);
    }
    out
}

/// An integer with `,` between groups of three digits.
pub fn integer(value: i64, group: bool) -> String {
    let digits = value.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if value < 0 {
        out.push('-');
    }
    for (i, digit) in digits.chars().enumerate() {
        if group && i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// Removes trailing zeros of the fraction (`1.50` to `1.5`, `2.00` to `2`).
pub fn trim_zeros(text: &str) -> String {
    if !text.contains('.') {
        return text.to_owned();
    }
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A duration as `1d 2h 3m 4s`, skipping zero units and showing at most `max_units` units
/// (0 means no limit). Zero seconds print as `0s`; negative durations get a leading `-`.
pub fn duration(seconds: i64, max_units: usize) -> String {
    if seconds == 0 {
        return "0s".into();
    }
    let negative = seconds < 0;
    let mut rest = seconds.unsigned_abs();
    let mut parts = Vec::new();
    for (unit, size) in [("d", 86_400u64), ("h", 3_600), ("m", 60), ("s", 1)] {
        let n = rest / size;
        rest %= size;
        if n > 0 {
            parts.push(format!("{n}{unit}"));
        }
    }
    if max_units > 0 {
        parts.truncate(max_units);
    }
    let text = parts.join(" ");
    if negative { format!("-{text}") } else { text }
}

/// A duration in milliseconds, see [`duration`].
pub fn duration_ms(millis: i64, max_units: usize) -> String {
    duration(millis.div_euclid(1000), max_units)
}

/// A clock such as `1:02:03` (`h:mm:ss`) or `02:03` when under an hour.
pub fn clock(seconds: i64) -> String {
    let negative = seconds < 0;
    let s = seconds.unsigned_abs();
    let (h, m, sec) = (s / 3600, s / 60 % 60, s % 60);
    let text = if h > 0 {
        format!("{h}:{m:02}:{sec:02}")
    } else {
        format!("{m:02}:{sec:02}")
    };
    if negative { format!("-{text}") } else { text }
}

/// The civil date of a day count since 1970-01-01 (proleptic Gregorian).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// Formats an instant (milliseconds since the Unix epoch, shifted by `offset_minutes`) with a
/// simple pattern.
///
/// Tokens: `yyyy`, `yy`, `MMM` (Jan), `MM`, `M`, `dd`, `d`, `EEE` (Mon), `HH`, `H`, `mm`,
/// `ss`, `SSS`. Text in single quotes is literal (`''` is a quote). Other characters are copied.
pub fn date(epoch_ms: i64, pattern: &str, offset_minutes: i32) -> String {
    let ms = epoch_ms.saturating_add(i64::from(offset_minutes) * 60_000);
    let days = ms.div_euclid(86_400_000);
    let in_day = ms.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    let weekday = (days + 3).rem_euclid(7) as usize;
    let (hour, minute, second, milli) = (
        in_day / 3_600_000,
        in_day / 60_000 % 60,
        in_day / 1000 % 60,
        in_day % 1000,
    );
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut i = 0;
    let mut run_end = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            if chars.get(i + 1) == Some(&'\'') {
                out.push('\'');
                i += 2;
                continue;
            }
            i += 1;
            while i < chars.len() {
                if chars[i] == '\'' {
                    if chars.get(i + 1) == Some(&'\'') {
                        out.push('\'');
                        i += 2;
                        continue;
                    }
                    break;
                }
                out.push(chars[i]);
                i += 1;
            }
            i += 1;
            continue;
        }
        // The run of equal characters is measured once, when it starts; later steps inside
        // the same run reuse its end, so a long run costs a single scan.
        if i >= run_end {
            run_end = i + chars[i..].iter().take_while(|&&x| x == c).count();
        }
        let run = run_end - i;
        let rendered = match (c, run) {
            ('y', 4..) => Some((4, format!("{year:04}"))),
            ('y', 2..=3) => Some((2, format!("{:02}", year.rem_euclid(100)))),
            ('M', 3..) => Some((3, MONTHS[month as usize - 1].to_owned())),
            ('M', 2) => Some((2, format!("{month:02}"))),
            ('M', 1) => Some((1, month.to_string())),
            ('d', 2..) => Some((2, format!("{day:02}"))),
            ('d', 1) => Some((1, day.to_string())),
            ('E', 3..) => Some((3, WEEKDAYS[weekday].to_owned())),
            ('H', 2..) => Some((2, format!("{hour:02}"))),
            ('H', 1) => Some((1, hour.to_string())),
            ('m', 2..) => Some((2, format!("{minute:02}"))),
            ('s', 2..) => Some((2, format!("{second:02}"))),
            ('S', 3..) => Some((3, format!("{milli:03}"))),
            _ => None,
        };
        match rendered {
            Some((used, text)) => {
                out.push_str(&text);
                i += used;
            }
            None => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// Reads a boolean from common words: `true/false`, `yes/no`, `on/off`, `1/0`, `y/n`.
pub fn parse_bool(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" | "1" | "y" | "t" => Some(true),
        "false" | "no" | "off" | "0" | "n" | "f" => Some(false),
        _ => None,
    }
}

/// A byte count in binary units (`B`, `KiB`, `MiB`, `GiB`, `TiB`, `PiB`, `EiB`) with `decimals`
/// fractional digits (none for plain bytes). A value that rounds up to 1024 moves to the next
/// unit, so `1023.999 KiB` is never shown as `1024.00 KiB`.
pub fn bytes(value: u64, decimals: usize) -> String {
    const UNITS: [&str; 7] = ["B", "KiB", "MiB", "GiB", "TiB", "PiB", "EiB"];
    if value < 1024 {
        return format!("{value} B");
    }
    let decimals = decimals.min(15);
    let mut scaled = value as f64;
    let mut unit = 0;
    while scaled >= 1024.0 && unit < UNITS.len() - 1 {
        scaled /= 1024.0;
        unit += 1;
    }
    let mut text = number(scaled, decimals, false);
    // `1023.999` rounds to `1024.00`: show it in the next unit instead.
    if unit < UNITS.len() - 1 && text.parse::<f64>().is_ok_and(|v| v >= 1024.0) {
        scaled /= 1024.0;
        unit += 1;
        text = number(scaled, decimals, false);
    }
    format!("{text} {}", UNITS[unit])
}

/// The configured word for a boolean.
pub fn boolean<'a>(value: bool, true_text: &'a str, false_text: &'a str) -> &'a str {
    if value { true_text } else { false_text }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_use_binary_units() {
        assert_eq!(bytes(0, 2), "0 B");
        assert_eq!(bytes(1023, 2), "1023 B");
        assert_eq!(bytes(1024, 2), "1.00 KiB");
        assert_eq!(bytes(1536, 1), "1.5 KiB");
        assert_eq!(bytes(1 << 20, 2), "1.00 MiB");
        assert_eq!(bytes(3 << 29, 2), "1.50 GiB");
        assert_eq!(bytes(1 << 40, 0), "1 TiB");
        assert_eq!(bytes(1 << 50, 2), "1.00 PiB");
        assert_eq!(bytes(u64::MAX, 2), "16.00 EiB");
    }

    #[test]
    fn bytes_never_round_up_to_1024() {
        // 1023.999 KiB would print as 1024.00 KiB.
        assert_eq!(bytes(1024 * 1024 - 1, 2), "1.00 MiB");
        assert_eq!(bytes(1024 * 1024 - 1, 3), "1023.999 KiB");
        assert_eq!(bytes(1024 * 1024 * 1024 - 1, 2), "1.00 GiB");
        // The largest unit has nowhere to go and stays as it is.
        assert_eq!(bytes(u64::MAX, 0), "16 EiB");
    }

    #[test]
    fn colorize_converts_codes() {
        assert_eq!(colorize("&aHello &lworld&r"), "§aHello §lworld§r");
        assert_eq!(colorize("&AB"), "§aB");
    }

    #[test]
    fn colorize_leaves_non_codes() {
        assert_eq!(colorize("Tom & Jerry"), "Tom & Jerry");
        assert_eq!(colorize("&z"), "&z");
        assert_eq!(colorize("a&"), "a&");
        assert_eq!(colorize(""), "");
    }

    #[test]
    fn colorize_double_amp_is_literal_before_a_code() {
        assert_eq!(colorize("&&a"), "&a");
    }

    #[test]
    fn colorize_hex() {
        assert_eq!(colorize("&#FF8800x"), "§x§f§f§8§8§0§0x");
        assert_eq!(colorize("&#12345"), "&#12345");
    }

    #[test]
    fn strip_removes_both_kinds() {
        assert_eq!(strip_colors("&aHi §lthere&r &#00ff00!"), "Hi there !");
        assert_eq!(strip_colors("plain"), "plain");
        assert_eq!(strip_colors("5 & 6"), "5 & 6");
    }

    #[test]
    fn keep_is_identity() {
        assert_eq!(colors("&aHi", ColorMode::Keep), "&aHi");
    }

    #[test]
    fn unicode_survives_color_handling() {
        assert_eq!(colorize("&a\u{00fc}\u{1f600}"), "§a\u{00fc}\u{1f600}");
    }

    #[test]
    fn numbers_group_and_round() {
        assert_eq!(number(1234567.891, 2, true), "1,234,567.89");
        assert_eq!(number(1234567.891, 0, true), "1,234,568");
        assert_eq!(number(1234567.891, 2, false), "1234567.89");
        assert_eq!(number(999.0, 2, true), "999.00");
        assert_eq!(number(1000.0, 0, true), "1,000");
        assert_eq!(number(-1234.5, 1, true), "-1,234.5");
        assert_eq!(number(0.0, 2, true), "0.00");
    }

    #[test]
    fn negative_zero_and_tiny_negatives_lose_the_sign() {
        assert_eq!(number(-0.0, 2, false), "0.00");
        assert_eq!(number(-0.001, 2, true), "0.00");
        assert_eq!(number(-0.6, 0, false), "-1");
    }

    #[test]
    fn special_floats() {
        assert_eq!(number(f64::NAN, 2, true), "NaN");
        assert_eq!(number(f64::INFINITY, 2, true), "Infinity");
        assert_eq!(number(f64::NEG_INFINITY, 2, true), "-Infinity");
    }

    #[test]
    fn integers() {
        assert_eq!(integer(1_000_000, true), "1,000,000");
        assert_eq!(integer(-12345, true), "-12,345");
        assert_eq!(integer(0, true), "0");
        assert_eq!(integer(42, false), "42");
    }

    #[test]
    fn trimming_zeros() {
        assert_eq!(trim_zeros("1.50"), "1.5");
        assert_eq!(trim_zeros("2.00"), "2");
        assert_eq!(trim_zeros("100"), "100");
        assert_eq!(trim_zeros("0.0"), "0");
    }

    #[test]
    fn durations() {
        assert_eq!(duration(0, 0), "0s");
        assert_eq!(duration(59, 0), "59s");
        assert_eq!(duration(61, 0), "1m 1s");
        assert_eq!(duration(3600, 0), "1h");
        assert_eq!(duration(90_061, 0), "1d 1h 1m 1s");
        assert_eq!(duration(90_061, 2), "1d 1h");
        assert_eq!(duration(-61, 0), "-1m 1s");
        assert_eq!(duration_ms(61_999, 0), "1m 1s");
        assert_eq!(duration_ms(-1, 0), "-1s");
    }

    #[test]
    fn clocks() {
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(125), "02:05");
        assert_eq!(clock(3725), "1:02:05");
        assert_eq!(clock(-5), "-00:05");
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(-719_468), (0, 3, 1));
    }

    #[test]
    fn dates_format() {
        // 2024-02-29 13:45:09.123 UTC
        let ms = 19_782 * 86_400_000 + (13 * 3600 + 45 * 60 + 9) * 1000 + 123;
        assert_eq!(date(ms, "yyyy-MM-dd HH:mm:ss", 0), "2024-02-29 13:45:09");
        assert_eq!(date(ms, "dd.MM.yy H:mm SSS", 0), "29.02.24 13:45 123");
        assert_eq!(date(ms, "EEE, d MMM yyyy", 0), "Thu, 29 Feb 2024");
        assert_eq!(date(ms, "M/d", 0), "2/29");
    }

    #[test]
    fn dates_apply_the_offset() {
        let ms = 19_782 * 86_400_000 + (23 * 3600 + 30 * 60) * 1000;
        assert_eq!(date(ms, "yyyy-MM-dd HH:mm", 60), "2024-03-01 00:30");
        assert_eq!(date(ms, "yyyy-MM-dd HH:mm", -24 * 60), "2024-02-28 23:30");
    }

    #[test]
    fn dates_quote_literals() {
        assert_eq!(date(0, "yyyy 'at' HH", 0), "1970 at 00");
        assert_eq!(date(0, "'it''s' yyyy", 0), "it's 1970");
        assert_eq!(date(0, "yyyy-xx", 0), "1970-xx");
        assert_eq!(date(0, "", 0), "");
    }

    #[test]
    fn dates_before_the_epoch() {
        assert_eq!(
            date(-1, "yyyy-MM-dd HH:mm:ss SSS", 0),
            "1969-12-31 23:59:59 999"
        );
        assert!(date(i64::MAX, "yyyy", 60).len() >= 4);
    }

    #[test]
    fn long_runs_of_equal_characters_are_linear() {
        let one_mib = 1 << 20;
        for c in ['y', 'M', 'd', 'x', 'S', 'E', 'H', 'm', 's'] {
            let pattern: String = std::iter::repeat_n(c, one_mib).collect();
            let started = std::time::Instant::now();
            let out = date(0, &pattern, 0);
            let took = started.elapsed();
            assert!(took.as_millis() < 500, "{c}: {took:?}");
            // Output stays within a small multiple of the pattern.
            assert!(out.len() <= pattern.len() * 2, "{c}: {}", out.len());
        }
    }

    #[test]
    fn quotes_escapes_and_non_ascii_in_patterns() {
        assert_eq!(date(0, "'at' HH", 0), "at 00");
        assert_eq!(date(0, "'abc", 0), "abc");
        assert_eq!(date(0, "'", 0), "");
        assert_eq!(date(0, "''", 0), "'");
        assert_eq!(date(0, "'o''clock' H", 0), "o'clock 0");
        assert_eq!(date(0, "yy'yy'yy", 0), "70yy70");
        assert_eq!(date(0, "'ä'yyyy'é", 0), "ä1970é");
        assert_eq!(date(0, "yyyy日MM月", 0), "1970日01月");
        assert_eq!(date(0, "'''", 0), "'");
        assert_eq!(date(0, "", 0), "");
        // A quote splits a run: the halves are separate tokens.
        assert_eq!(date(0, "y'|'yyyy", 0), "y|1970");
    }

    #[test]
    fn runs_split_into_tokens_as_before() {
        assert_eq!(date(0, "yyyyyy", 0), "197070");
        assert_eq!(date(0, "yyyyyyy", 0), "197070y");
        assert_eq!(date(0, "MMMMM", 0), "Jan01");
        assert_eq!(date(0, "xxxx", 0), "xxxx");
    }

    #[test]
    fn booleans() {
        assert_eq!(parse_bool(" Yes "), Some(true));
        assert_eq!(parse_bool("OFF"), Some(false));
        assert_eq!(parse_bool("maybe"), None);
        assert_eq!(boolean(true, "yes", "no"), "yes");
        assert_eq!(boolean(false, "yes", "no"), "no");
    }
}
