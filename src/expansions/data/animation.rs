//! Frame arithmetic for time-driven placeholders (`custom` animations and cycling lists).
//!
//! The frame follows the wall clock, not a counter, so every player sees the same frame and a
//! reload does not restart it.

/// The shortest interval between two frames (one server tick).
pub const MIN_INTERVAL_MS: u64 = 50;
/// The longest interval (one hour).
pub const MAX_INTERVAL_MS: u64 = 3_600_000;
/// The default interval.
pub const DEFAULT_INTERVAL_MS: u64 = 1000;
/// Milliseconds in one server tick.
pub const TICK_MS: u64 = 50;

/// What happens after the last frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    /// Back to the first frame.
    Loop,
    /// Backwards to the first frame, then forwards again.
    PingPong,
}

impl Playback {
    /// Reads `loop` or `pingpong` (case and `-`/`_` ignored).
    pub fn parse(text: &str) -> Option<Self> {
        match text
            .trim()
            .to_ascii_lowercase()
            .replace(['-', '_'], "")
            .as_str()
        {
            "loop" | "cycle" => Some(Self::Loop),
            "pingpong" | "bounce" => Some(Self::PingPong),
            _ => None,
        }
    }
}

/// The index (0-based) of the frame shown at `now_ms`. `len` 0 gives 0.
pub fn frame_index(now_ms: i64, interval_ms: u64, len: usize, playback: Playback) -> usize {
    if len <= 1 {
        return 0;
    }
    let interval = interval_ms.clamp(MIN_INTERVAL_MS, MAX_INTERVAL_MS);
    let step = u64::try_from(now_ms.max(0)).unwrap_or(0) / interval;
    let len64 = len as u64;
    let index = match playback {
        Playback::Loop => step % len64,
        Playback::PingPong => {
            let period = 2 * len64 - 2;
            let p = step % period;
            if p < len64 { p } else { period - p }
        }
    };
    usize::try_from(index).unwrap_or(0)
}

/// Reads `interval_ms` or `interval_ticks` from a config table. Both at once is an error.
pub fn parse_interval(table: &toml::Table) -> Result<u64, String> {
    let ms = table.get("interval_ms");
    let ticks = table.get("interval_ticks");
    let (value, factor, key) = match (ms, ticks) {
        (Some(_), Some(_)) => {
            return Err("give either interval_ms or interval_ticks, not both".into());
        }
        (Some(v), None) => (v, 1, "interval_ms"),
        (None, Some(v)) => (v, TICK_MS, "interval_ticks"),
        (None, None) => return Ok(DEFAULT_INTERVAL_MS),
    };
    let n = value
        .as_integer()
        .and_then(|n| u64::try_from(n).ok())
        .ok_or_else(|| format!("{key} must be a positive whole number"))?;
    let ms = n.saturating_mul(factor);
    if !(MIN_INTERVAL_MS..=MAX_INTERVAL_MS).contains(&ms) {
        return Err(format!(
            "{key} is out of range (the interval must be {MIN_INTERVAL_MS} to {MAX_INTERVAL_MS} ms)"
        ));
    }
    Ok(ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loop_follows_the_clock() {
        let f = |t| frame_index(t, 1000, 3, Playback::Loop);
        assert_eq!(
            [f(0), f(999), f(1000), f(2500), f(3000), f(7000)],
            [0, 0, 1, 2, 0, 1]
        );
    }

    #[test]
    fn pingpong_bounces() {
        let seq: Vec<usize> = (0..8)
            .map(|i| frame_index(i * 100, 100, 4, Playback::PingPong))
            .collect();
        assert_eq!(seq, [0, 1, 2, 3, 2, 1, 0, 1]);
    }

    #[test]
    fn degenerate_inputs_do_not_panic() {
        assert_eq!(frame_index(5, 100, 0, Playback::Loop), 0);
        assert_eq!(frame_index(500, 100, 1, Playback::PingPong), 0);
        assert_eq!(frame_index(-5000, 100, 3, Playback::Loop), 0);
        assert!(frame_index(i64::MAX, 0, 3, Playback::PingPong) < 3);
        assert!(frame_index(i64::MAX, u64::MAX, 3, Playback::Loop) < 3);
    }

    #[test]
    fn interval_is_read_and_validated() {
        let t = |s: &str| s.parse::<toml::Table>().unwrap();
        assert_eq!(parse_interval(&t("")), Ok(1000));
        assert_eq!(parse_interval(&t("interval_ms = 250")), Ok(250));
        assert_eq!(parse_interval(&t("interval_ticks = 10")), Ok(500));
        assert!(parse_interval(&t("interval_ms = 1")).is_err());
        assert!(parse_interval(&t("interval_ms = 99999999")).is_err());
        assert!(parse_interval(&t("interval_ms = -5")).is_err());
        assert!(parse_interval(&t("interval_ms = \"fast\"")).is_err());
        assert!(parse_interval(&t("interval_ms = 100\ninterval_ticks = 2")).is_err());
        assert!(parse_interval(&t("interval_ticks = 9223372036854775807")).is_err());
    }

    #[test]
    fn playback_names() {
        assert_eq!(Playback::parse("Ping-Pong"), Some(Playback::PingPong));
        assert_eq!(Playback::parse("loop"), Some(Playback::Loop));
        assert_eq!(Playback::parse("x"), None);
    }
}
