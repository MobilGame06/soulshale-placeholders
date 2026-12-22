//! The `util` group: `math`, `formatter`, `string`, `progress`, `changeoutput`, `random`.
//!
//! Everything here is pure text and number work on the request parameters. Parameters arrive
//! with their nested `{}` placeholders resolved already; an expansion calls
//! [`Context::resolve`](crate::engine::Context::resolve) only when a `%` is left over.
//!
//! Shared conventions (documented in `docs/ref/util.md`):
//!
//! * `_` separates parameters, so the LAST parameter of a placeholder is always free text that
//!   may contain `_`; the parameters before it must not;
//! * in the other text parameters (needle, separator, pad character, ...) `<underscore>` stands
//!   for `_` and `<space>` for a space;
//! * malformed input answers `None` (the text stays as written) unless a placeholder says
//!   otherwise.

use std::sync::Arc;

use crate::engine::Expansion;
use crate::settings::Settings;
use crate::snapshot::Snapshot;

/// The author and version every util expansion reports.
const AUTHOR: &str = "Soulshale";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The longest text a util placeholder produces by itself (`repeat`, `pad`).
pub const MAX_OUTPUT_CHARS: usize = 4096;

/// Implements [`Expansion`] for a unit struct from an id, a description, the placeholder list
/// and an `fn(&Context, &str) -> Option<String>`.
macro_rules! expansion {
    ($name:ident, $id:literal, $desc:literal, [$($ph:literal),* $(,)?], $eval:path) => {
        #[doc = concat!("The `", $id, "` expansion.")]
        pub struct $name;

        impl $crate::engine::Expansion for $name {
            fn identifier(&self) -> &str {
                $id
            }
            fn author(&self) -> &str {
                $crate::expansions::util::AUTHOR
            }
            fn version(&self) -> &str {
                $crate::expansions::util::VERSION
            }
            fn description(&self) -> &str {
                $desc
            }
            fn placeholders(&self) -> Vec<String> {
                vec![$($ph.to_owned()),*]
            }
            fn request(
                &self,
                cx: &$crate::engine::Context<'_>,
                params: &str,
            ) -> Option<String> {
                $eval(cx, params)
            }
        }
    };
}

pub mod changeoutput;
pub mod formatter;
pub mod math;
pub mod progress;
pub mod random;
pub mod string;

/// The expansions of this group.
pub fn all(_settings: &Settings, _snapshot: &Snapshot) -> Vec<Arc<dyn Expansion>> {
    vec![
        Arc::new(math::Math),
        Arc::new(formatter::Formatter),
        Arc::new(string::Str),
        Arc::new(progress::Progress),
        Arc::new(changeoutput::ChangeOutput),
        Arc::new(random::Random::new()),
    ]
}

// Shared helpers.

/// Parses a finite decimal number (no `inf`, `nan`, no surrounding space beyond a trim).
pub(crate) fn parse_num(text: &str) -> Option<f64> {
    let t = text.trim();
    if t.is_empty() || t.len() > 400 {
        return None;
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Resolves the text aliases of non-free arguments: `<underscore>` and `<space>`.
pub(crate) fn alias(arg: &str) -> String {
    if arg.contains('<') {
        arg.replace("<underscore>", "_").replace("<space>", " ")
    } else {
        arg.to_owned()
    }
}

/// `text` with every `from` replaced by `to`, or `None` when the result would exceed
/// `max_bytes`. The size is computed before anything is allocated, so a small request cannot
/// ask for gigabytes (`from` is not empty).
pub(crate) fn replace_bounded(
    text: &str,
    from: &str,
    to: &str,
    max_bytes: usize,
) -> Option<String> {
    if from.is_empty() {
        return None;
    }
    let hits = text.matches(from).count();
    let size = text
        .len()
        .saturating_sub(hits.saturating_mul(from.len()))
        .saturating_add(hits.saturating_mul(to.len()));
    (size <= max_bytes).then(|| text.replace(from, to))
}

/// Strips `name_` from the front of `params` and returns the rest. `name` alone gives `""`.
pub(crate) fn strip_op<'a>(params: &'a str, name: &str) -> Option<&'a str> {
    let rest = params.strip_prefix(name)?;
    if rest.is_empty() {
        Some("")
    } else {
        rest.strip_prefix('_')
    }
}

/// Splits `rest` into exactly `n` leading arguments plus the free text that follows them.
/// `None` when there are fewer than `n` separators.
pub(crate) fn args(rest: &str, n: usize) -> Option<(Vec<&str>, &str)> {
    let mut parts: Vec<&str> = rest.splitn(n + 1, '_').collect();
    if parts.len() != n + 1 {
        return None;
    }
    let text = parts.pop()?;
    Some((parts, text))
}

/// How a number is rounded to a number of places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rounding {
    /// Away from zero.
    Up,
    /// Towards zero.
    Down,
    /// Towards positive infinity.
    Ceiling,
    /// Towards negative infinity.
    Floor,
    /// Nearest, ties away from zero.
    HalfUp,
    /// Nearest, ties towards zero.
    HalfDown,
    /// Nearest, ties to the even neighbour.
    HalfEven,
}

impl Rounding {
    /// The mode named `name` (`up`, `down`, `ceiling`, `floor`, `halfup`, `halfdown`,
    /// `halfeven`; `half_up` style names are not usable because `_` separates parameters).
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "up" => Self::Up,
            "down" => Self::Down,
            "ceiling" | "ceil" => Self::Ceiling,
            "floor" => Self::Floor,
            "halfup" => Self::HalfUp,
            "halfdown" => Self::HalfDown,
            "halfeven" => Self::HalfEven,
            _ => return None,
        })
    }
}

/// `value` rounded to `places` decimal places. Tiny binary representation errors do not flip
/// a tie (`2.675` rounds half up to `2.68`).
pub fn round_to(value: f64, places: usize, mode: Rounding) -> f64 {
    let places = places.min(15);
    let scale = 10f64.powi(places as i32);
    let scaled = value * scale;
    if !scaled.is_finite() || scaled.abs() >= 1e15 {
        return value;
    }
    let eps = 1e-9;
    // Snap values that are an integer up to floating point noise (0.1 * 3 * 100).
    let near = scaled.round();
    let scaled = if (scaled - near).abs() < eps * scaled.abs().max(1.0) {
        near
    } else {
        scaled
    };
    let negative = scaled < 0.0;
    let a = scaled.abs();
    let floor = a.floor();
    let diff = a - floor;
    let tie = (diff - 0.5).abs() < eps;
    let rounded = match mode {
        Rounding::Up => a.ceil(),
        Rounding::Down => floor,
        Rounding::Ceiling => {
            if negative {
                floor
            } else {
                a.ceil()
            }
        }
        Rounding::Floor => {
            if negative {
                a.ceil()
            } else {
                floor
            }
        }
        Rounding::HalfUp => {
            if tie || diff > 0.5 {
                floor + 1.0
            } else {
                floor
            }
        }
        Rounding::HalfDown => {
            if !tie && diff > 0.5 {
                floor + 1.0
            } else {
                floor
            }
        }
        Rounding::HalfEven => {
            if tie {
                if floor % 2.0 == 0.0 {
                    floor
                } else {
                    floor + 1.0
                }
            } else if diff > 0.5 {
                floor + 1.0
            } else {
                floor
            }
        }
    };
    let result = if negative { -rounded } else { rounded } / scale;
    if result == 0.0 { 0.0 } else { result }
}

/// Parses the option head of the rounding placeholders: `3`, `3:up`, `:up`.
/// Returns `(precision, mode)`; `None` when `head` is not such an option.
pub(crate) fn parse_precision_mode(head: &str) -> Option<(Option<usize>, Option<Rounding>)> {
    let (p, m) = match head.split_once(':') {
        Some((p, m)) => (p, Some(m)),
        None => (head, None),
    };
    let precision = if p.is_empty() {
        None
    } else if p.len() <= 2 && p.bytes().all(|b| b.is_ascii_digit()) {
        Some(p.parse::<usize>().ok()?.min(15))
    } else {
        return None;
    };
    let mode = match m {
        Some(name) => Some(Rounding::parse(name)?),
        None => None,
    };
    if precision.is_none() && mode.is_none() {
        return None;
    }
    Some((precision, mode))
}

#[cfg(test)]
pub(crate) mod testing {
    use crate::engine::Registry;
    use crate::settings::Settings;
    use crate::snapshot::Snapshot;

    /// A registry holding every util expansion.
    pub fn registry() -> Registry {
        let r = Registry::new(Settings::default(), Snapshot::new());
        r.set_error_log(std::sync::Arc::new(|_| {}));
        for e in super::all(&Settings::default(), &Snapshot::new()) {
            r.register(e, "builtin").unwrap();
        }
        r
    }

    /// The value of `%<id>_<params>%` through the registry.
    pub fn get(id: &str, params: &str) -> Option<String> {
        registry().value(id, params, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_modes() {
        let cases = [
            (2.5, 0, Rounding::HalfUp, 3.0),
            (2.5, 0, Rounding::HalfDown, 2.0),
            (2.5, 0, Rounding::HalfEven, 2.0),
            (3.5, 0, Rounding::HalfEven, 4.0),
            (-2.5, 0, Rounding::HalfUp, -3.0),
            (-2.5, 0, Rounding::HalfDown, -2.0),
            (2.675, 2, Rounding::HalfUp, 2.68),
            (1.1, 0, Rounding::Up, 2.0),
            (-1.1, 0, Rounding::Up, -2.0),
            (1.9, 0, Rounding::Down, 1.0),
            (-1.9, 0, Rounding::Down, -1.0),
            (1.1, 0, Rounding::Ceiling, 2.0),
            (-1.1, 0, Rounding::Ceiling, -1.0),
            (1.9, 0, Rounding::Floor, 1.0),
            (-1.1, 0, Rounding::Floor, -2.0),
            (0.30000000000000004, 1, Rounding::Up, 0.3),
            (1234.5678, 2, Rounding::HalfUp, 1234.57),
            (-0.001, 2, Rounding::HalfUp, 0.0),
        ];
        for (v, p, m, want) in cases {
            let got = round_to(v, p, m);
            assert!((got - want).abs() < 1e-12, "{v} {p} {m:?}: {got} != {want}");
        }
    }

    #[test]
    fn rounding_leaves_huge_values() {
        assert_eq!(round_to(1e300, 2, Rounding::HalfUp), 1e300);
        assert_eq!(round_to(f64::MAX, 15, Rounding::Up), f64::MAX);
    }

    #[test]
    fn rounding_names() {
        assert_eq!(Rounding::parse("HalfUp"), Some(Rounding::HalfUp));
        assert_eq!(Rounding::parse("half_up"), None);
        assert_eq!(Rounding::parse("ceiling"), Some(Rounding::Ceiling));
    }

    #[test]
    fn precision_mode_heads() {
        assert_eq!(parse_precision_mode("3"), Some((Some(3), None)));
        assert_eq!(
            parse_precision_mode("2:up"),
            Some((Some(2), Some(Rounding::Up)))
        );
        assert_eq!(
            parse_precision_mode(":floor"),
            Some((None, Some(Rounding::Floor)))
        );
        assert_eq!(parse_precision_mode("99"), Some((Some(15), None)));
        assert_eq!(parse_precision_mode("123"), None);
        assert_eq!(parse_precision_mode("x"), None);
        assert_eq!(parse_precision_mode("2:bogus"), None);
        assert_eq!(parse_precision_mode(":"), None);
        assert_eq!(parse_precision_mode(""), None);
    }

    #[test]
    fn helpers() {
        assert_eq!(parse_num(" 1.5 "), Some(1.5));
        assert_eq!(parse_num("nan"), None);
        assert_eq!(parse_num("inf"), None);
        assert_eq!(parse_num(""), None);
        assert_eq!(parse_num("1e5"), Some(100_000.0));
        assert_eq!(alias("a<underscore>b<space>c"), "a_b c");
        assert_eq!(alias("plain"), "plain");
        assert_eq!(strip_op("length_abc", "length"), Some("abc"));
        assert_eq!(strip_op("length", "length"), Some(""));
        assert_eq!(strip_op("lengthy_abc", "length"), None);
        let (a, t) = args("1_2_x_y", 2).unwrap();
        assert_eq!((a, t), (vec!["1", "2"], "x_y"));
        assert!(args("1", 2).is_none());
    }

    #[test]
    fn group_lists_six_expansions() {
        let all = all(&Settings::default(), &Snapshot::new());
        let ids: Vec<_> = all.iter().map(|e| e.identifier().to_owned()).collect();
        assert_eq!(
            ids,
            [
                "math",
                "formatter",
                "string",
                "progress",
                "changeoutput",
                "random"
            ]
        );
        for e in &all {
            assert!(crate::engine::valid_identifier(e.identifier()));
            assert!(!e.placeholders().is_empty());
            assert!(!e.description().is_empty());
        }
    }
}
