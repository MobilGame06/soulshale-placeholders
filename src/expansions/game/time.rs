//! The `time` expansion: the current date and time in the configured format and offset.
//!
//! `%time_<pattern>%` formats now with a [`format::date`] pattern (case matters: `MM` is the
//! month, `mm` the minute). A fixed keyword wins over a pattern of the same name.

use crate::engine::{Context, Expansion, format};

use super::{AUTHOR, MAX_PATTERN_BYTES, VERSION, after_key, listing};

const KEYS: &[&str] = &[
    "now",
    "date",
    "clock",
    "year",
    "month",
    "day",
    "hour",
    "minute",
    "second",
    "weekday",
    "unix",
    "millis",
    "offset",
    "utc",
    "utc_<pattern>",
    "<pattern>",
];

/// `%time_...%`.
pub struct TimeExpansion;

impl Expansion for TimeExpansion {
    fn identifier(&self) -> &str {
        "time"
    }
    fn author(&self) -> &str {
        AUTHOR
    }
    fn version(&self) -> &str {
        VERSION
    }
    fn description(&self) -> &str {
        "The current date and time: configured format, patterns, unix time."
    }
    fn placeholders(&self) -> Vec<String> {
        listing("time", KEYS)
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        if params.is_empty() || params.len() > MAX_PATTERN_BYTES + 4 {
            return None;
        }
        let settings = cx.settings();
        let offset = settings.format.utc_offset_minutes;
        let now = cx.now_ms();
        let at = |pattern: &str| format::date(now, pattern, offset);
        let key = params.to_ascii_lowercase();
        let fixed = match key.as_str() {
            "now" => Some(at(&settings.format.date_format)),
            "date" => Some(at("yyyy-MM-dd")),
            "clock" => Some(at("HH:mm:ss")),
            "year" => Some(at("yyyy")),
            "month" => Some(at("MM")),
            "day" => Some(at("dd")),
            "hour" => Some(at("HH")),
            "minute" => Some(at("mm")),
            "second" => Some(at("ss")),
            "weekday" => Some(at("EEE")),
            "unix" => Some(now.div_euclid(1000).to_string()),
            "millis" => Some(now.to_string()),
            "offset" => Some(offset_text(offset)),
            "utc" => Some(format::date(now, &settings.format.date_format, 0)),
            _ => None,
        };
        if fixed.is_some() {
            return fixed;
        }
        if let Some(pattern) = after_key(params, "utc") {
            return (pattern.len() <= MAX_PATTERN_BYTES && has_token(pattern))
                .then(|| format::date(now, pattern, 0));
        }
        (params.len() <= MAX_PATTERN_BYTES && has_token(params)).then(|| at(params))
    }
}

/// `+02:00` for 120 minutes.
pub fn offset_text(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let m = minutes.unsigned_abs();
    format!("{sign}{:02}:{:02}", m / 60, m % 60)
}

/// Whether a pattern has at least one date token, so a typo such as `%time_qrz%` is left
/// unresolved instead of printing itself. Quoted text alone counts as a pattern.
fn has_token(pattern: &str) -> bool {
    pattern.contains('\'') || pattern.chars().any(|c| "yMdEHmsS".contains(c))
}

#[cfg(test)]
mod tests {
    use super::super::testing::{registry, val};
    use super::*;
    use crate::settings::Settings;

    fn v(ph: &str) -> Option<String> {
        val(&registry(), ph, None)
    }

    fn digits(s: &str, n: usize) -> bool {
        s.len() == n && s.bytes().all(|b| b.is_ascii_digit())
    }

    #[test]
    fn keywords() {
        let now = v("time_now").expect("now");
        assert_eq!(now.len(), 19);
        assert!(v("time_date").is_some_and(|d| d.len() == 10 && d.as_bytes()[4] == b'-'));
        assert!(v("time_clock").is_some_and(|d| d.len() == 8 && d.as_bytes()[2] == b':'));
        assert!(v("time_year").is_some_and(|d| digits(&d, 4)));
        assert!(v("time_month").is_some_and(|d| digits(&d, 2)));
        assert!(v("time_day").is_some_and(|d| digits(&d, 2)));
        assert!(v("time_hour").is_some_and(|d| digits(&d, 2)));
        assert!(v("time_minute").is_some_and(|d| digits(&d, 2)));
        assert!(v("time_second").is_some_and(|d| digits(&d, 2)));
        assert!(v("time_weekday").is_some_and(|d| d.len() == 3));
        assert_eq!(v("time_offset").as_deref(), Some("+00:00"));
        assert_eq!(v("time_NOW").map(|s| s.len()), Some(19));
    }

    #[test]
    fn unix_and_millis_agree() {
        let secs: i64 = v("time_unix").and_then(|s| s.parse().ok()).expect("unix");
        let millis: i64 = v("time_millis")
            .and_then(|s| s.parse().ok())
            .expect("millis");
        assert!((millis / 1000 - secs).abs() <= 1);
        assert!(secs > 1_700_000_000);
    }

    #[test]
    fn patterns_are_case_sensitive() {
        let month = v("time_MM").expect("MM");
        let minute = v("time_mm").expect("mm");
        assert!(digits(&month, 2) && digits(&minute, 2));
        assert!(v("time_yyyy-MM-dd").is_some_and(|d| d.len() == 10));
        assert!(v("time_HH:mm").is_some_and(|d| d.len() == 5));
        assert_eq!(v("time_'at'").as_deref(), Some("at"));
        assert_eq!(v("time_yyyy_MM").map(|s| s.len()), Some(7));
    }

    #[test]
    fn the_pattern_cap_is_1024_bytes() {
        assert_eq!(MAX_PATTERN_BYTES, 1024);
        let at_cap = "y".repeat(MAX_PATTERN_BYTES);
        assert!(v(&format!("time_{at_cap}")).is_some());
        assert_eq!(v(&format!("time_{at_cap}y")), None);
    }

    #[test]
    fn utc_ignores_the_offset() {
        let r = registry();
        let mut settings = Settings::default();
        settings.format.utc_offset_minutes = 600;
        r.set_settings(settings);
        assert_eq!(val(&r, "time_offset", None).as_deref(), Some("+10:00"));
        let local: i64 = val(&r, "time_hour", None)
            .and_then(|s| s.parse().ok())
            .expect("hour");
        let utc: i64 = val(&r, "time_utc_HH", None)
            .and_then(|s| s.parse().ok())
            .expect("utc");
        assert_eq!((utc + 10).rem_euclid(24), local);
        assert!(val(&r, "time_utc", None).is_some_and(|s| s.len() == 19));
    }

    #[test]
    fn offset_text_formats() {
        assert_eq!(offset_text(0), "+00:00");
        assert_eq!(offset_text(120), "+02:00");
        assert_eq!(offset_text(-330), "-05:30");
        assert!(offset_text(i32::MIN).starts_with('-'));
    }

    #[test]
    fn typos_and_empty_stay() {
        for ph in [
            "time",
            "time_",
            "time_qrz",
            "time_utc_",
            "time_utc_qrz",
            "time_nowx",
            "time__",
        ] {
            assert_eq!(v(ph), None, "{ph}");
        }
    }

    #[test]
    fn needs_no_player() {
        assert!(val(&registry(), "time_now", Some(99)).is_some());
    }

    #[test]
    fn unicode_literal_in_quotes() {
        assert_eq!(
            v("time_'Uhr: 'HH").map(|s| s.starts_with("Uhr: ")),
            Some(true)
        );
    }
}
