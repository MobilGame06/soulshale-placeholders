//! The `server` expansion: online count, TPS, MSPT, memory and CPU use, version, MOTD, uptime and per-world counts.

use crate::engine::{Context, Expansion, format};
use crate::snapshot::{ServerData, TickWindow};

use super::versions::{self, KNOWN_VERSIONS};
use super::{AUTHOR, MAX_PATTERN_BYTES, VERSION, after_key, find_world, listing};

/// TPS at or above this value is green in `tps_colored`.
pub const TPS_GOOD: f64 = 18.0;
/// TPS at or above this value (and below [`TPS_GOOD`]) is yellow, below it red.
pub const TPS_OK: f64 = 15.0;
/// MSPT at or below this value is green in `mspt_colored`.
pub const MSPT_GOOD: f64 = 40.0;
/// MSPT at or below this value (and above [`MSPT_GOOD`]) is yellow, above it red.
pub const MSPT_OK: f64 = 50.0;

const KEYS: &[&str] = &[
    "online",
    "online_<world>",
    "max_players",
    "tps",
    "tps_colored",
    "mspt",
    "mspt_colored",
    "tps_1m",
    "tps_5m",
    "tps_1m_colored",
    "tps_5m_colored",
    "mspt_mean",
    "mspt_median",
    "mspt_p95",
    "mspt_min",
    "mspt_max",
    "mspt_<stat>_<1m|5m>",
    "mspt_<stat>_colored",
    "tick",
    "tick_rate",
    "memory_used",
    "memory_used_formatted",
    "memory_limit",
    "memory_limit_formatted",
    "memory_percent",
    "cpu_used",
    "cpu_max",
    "cpu_percent",
    "motd",
    "motd_plain",
    "protocol",
    "version",
    "version_name",
    "game_version",
    "name",
    "software",
    "software_version",
    "uptime",
    "uptime_seconds",
    "uptime_ms",
    "started",
    "started_ms",
    "time",
    "time_<pattern>",
];

/// `%server_...%`.
pub struct ServerExpansion;

impl Expansion for ServerExpansion {
    fn identifier(&self) -> &str {
        "server"
    }
    fn author(&self) -> &str {
        AUTHOR
    }
    fn version(&self) -> &str {
        VERSION
    }
    fn description(&self) -> &str {
        "Server numbers: online players, TPS, MSPT, memory and CPU use, ticks, MOTD, game version, software, protocol, uptime and the date."
    }
    fn placeholders(&self) -> Vec<String> {
        listing("server", KEYS)
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        let snapshot = cx.snapshot();
        let settings = cx.settings();
        if let Some(arg) = after_key(params, "online") {
            return find_world(snapshot, None, arg).map(|w| w.players.to_string());
        }
        if let Some(pattern) = after_key(params, "time") {
            if pattern.len() > MAX_PATTERN_BYTES {
                return None;
            }
            return Some(format::date(
                cx.now_ms(),
                pattern,
                settings.format.utc_offset_minutes,
            ));
        }
        let key = params.to_ascii_lowercase();
        let s = snapshot.server();
        let decimals = settings.format.number_decimals;
        // TPS, MSPT and the tick count are zero before the first refresh: unknown, not zero.
        let measured = s.refreshed_at_ms > 0;
        let uptime_ms = || cx.now_ms().saturating_sub(s.started_at_ms).max(0);
        let out = match key.as_str() {
            "online" => s.online.to_string(),
            "max_players" => s.max_players.to_string(),
            "tps" => format::number(clamp_tps(s.tps, s.tick_rate, measured)?, decimals, false),
            "tps_colored" => {
                let tps = clamp_tps(s.tps, s.tick_rate, measured)?;
                format!("{}{}", tps_color(tps), format::number(tps, decimals, false))
            }
            "mspt" => format::number(finite_measured(s.mspt, measured)?, decimals, false),
            "mspt_colored" => {
                let mspt = finite_measured(s.mspt, measured)?;
                format!(
                    "{}{}",
                    mspt_color(mspt),
                    format::number(mspt, decimals, false)
                )
            }
            "tick" => measured.then(|| s.tick.to_string())?,
            "tick_rate" => format::number(finite_measured(s.tick_rate, measured)?, decimals, false),
            "memory_used" => s.resources.memory_used?.to_string(),
            "memory_used_formatted" => format::bytes(s.resources.memory_used?, decimals),
            "memory_limit" => s.resources.memory_limit.filter(|l| *l > 0)?.to_string(),
            "memory_limit_formatted" => {
                format::bytes(s.resources.memory_limit.filter(|l| *l > 0)?, decimals)
            }
            "memory_percent" => {
                let r = &s.resources;
                format::number(
                    percent(r.memory_used? as f64, r.memory_limit? as f64)?,
                    decimals,
                    false,
                )
            }
            "cpu_used" => format::number(cores(s.resources.cpu_used)?, decimals, false),
            "cpu_max" => format::number(positive(s.resources.cpu_cores)?, decimals, false),
            "cpu_percent" => {
                let r = &s.resources;
                format::number(percent(cores(r.cpu_used)?, r.cpu_cores?)?, decimals, false)
            }
            "motd" => s.motd.clone()?,
            "motd_plain" => s.motd_plain.clone()?,
            "protocol" => s
                .version
                .as_ref()
                .map(|v| v.protocol)
                .or(s.protocol)?
                .to_string(),
            "version" | "version_name" => {
                if !settings.server.version_name.is_empty() {
                    settings.server.version_name.clone()
                } else if let Some(v) = s.version.as_ref().filter(|v| !v.game.is_empty()) {
                    v.game.clone()
                } else {
                    versions::version_name(KNOWN_VERSIONS, s.protocol, "")
                }
            }
            "game_version" => s.version.as_ref().map(|v| v.game.clone())?,
            "name" | "software" => s.version.as_ref().map(|v| v.software.clone())?,
            "software_version" => s.version.as_ref().map(|v| v.software_version.clone())?,
            "uptime" => format::duration_ms(uptime_ms(), 0),
            "uptime_seconds" => (uptime_ms() / 1000).to_string(),
            "uptime_ms" => uptime_ms().to_string(),
            "started" => format::date(
                s.started_at_ms,
                &settings.format.date_format,
                settings.format.utc_offset_minutes,
            ),
            "started_ms" => s.started_at_ms.to_string(),
            "time" => format::date(
                cx.now_ms(),
                &settings.format.date_format,
                settings.format.utc_offset_minutes,
            ),
            _ => return window_value(&s, &key, decimals, measured),
        };
        Some(out)
    }
}

/// A figure of a tick window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stat {
    Tps,
    Mean,
    Median,
    P95,
    Min,
    Max,
}

/// What `%server_tps_<window>[_colored]%` and `%server_mspt_<stat>[_<window>][_colored]%` ask.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WindowKey {
    stat: Stat,
    /// `true` for the five minutes, `false` for the minute.
    five_minutes: bool,
    colored: bool,
}

/// Parses a lower-case key such as `tps_5m`, `mspt_p95`, `mspt_max_5m_colored`. The window of
/// an `mspt_` key is the minute when none is named; `tps_` needs one (`tps` alone is the
/// 100-tick figure). Anything else is `None`.
fn parse_window_key(key: &str) -> Option<WindowKey> {
    let window = |t: &str| match t {
        "1m" => Some(false),
        "5m" => Some(true),
        _ => None,
    };
    let mut parts = key.split('_');
    let (stat, mut five_minutes, named) = match parts.next()? {
        "tps" => (Stat::Tps, window(parts.next()?)?, true),
        "mspt" => {
            let stat = match parts.next()? {
                "mean" => Stat::Mean,
                "median" => Stat::Median,
                "p95" => Stat::P95,
                "min" => Stat::Min,
                "max" => Stat::Max,
                _ => return None,
            };
            (stat, false, false)
        }
        _ => return None,
    };
    let mut colored = false;
    let mut rest = parts.next();
    if !named && let Some(w) = rest.and_then(window) {
        five_minutes = w;
        rest = parts.next();
    }
    if rest == Some("colored") {
        colored = true;
        rest = parts.next();
    }
    if rest.is_some() || parts.next().is_some() {
        return None;
    }
    Some(WindowKey {
        stat,
        five_minutes,
        colored,
    })
}

/// The value of a window placeholder. An unknown key, a window that is not measured (too few
/// ticks, a failed read, no refresh yet) and a broken figure all give `None` (unresolved).
fn window_value(server: &ServerData, key: &str, decimals: usize, measured: bool) -> Option<String> {
    let key = parse_window_key(key)?;
    let window: TickWindow = if key.five_minutes {
        server.window_5m
    } else {
        server.window_1m
    }
    .filter(|_| measured)?;
    let value = match key.stat {
        Stat::Tps => clamp_tps(window.tps, server.tick_rate, true)?,
        Stat::Mean => window.mean,
        Stat::Median => window.median,
        Stat::P95 => window.p95,
        Stat::Min => window.min,
        Stat::Max => window.max,
    };
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let number = format::number(value, decimals, false);
    let color = match (key.colored, key.stat) {
        (false, _) => "",
        (true, Stat::Tps) => tps_color(value.min(cap_of(server.tick_rate))),
        (true, _) => mspt_color(value),
    };
    Some(format!("{color}{number}"))
}

fn cap_of(tick_rate: f64) -> f64 {
    if tick_rate.is_finite() && tick_rate > 0.0 {
        tick_rate
    } else {
        20.0
    }
}

fn finite_measured(value: f64, measured: bool) -> Option<f64> {
    (measured && value.is_finite() && value >= 0.0).then_some(value)
}

/// A core count that is finite and not negative.
fn cores(value: Option<f64>) -> Option<f64> {
    value.filter(|v| v.is_finite() && *v >= 0.0)
}

/// A figure that is finite and above zero.
fn positive(value: Option<f64>) -> Option<f64> {
    value.filter(|v| v.is_finite() && *v > 0.0)
}

/// `used` as a percentage of `limit`; `None` for a limit that is zero, negative or not finite.
fn percent(used: f64, limit: f64) -> Option<f64> {
    let limit = positive(Some(limit))?;
    let used = cores(Some(used))?;
    Some(used / limit * 100.0)
}

/// A TPS is never shown above the tick rate (a catch-up burst can report more).
fn clamp_tps(tps: f64, tick_rate: f64, measured: bool) -> Option<f64> {
    let tps = finite_measured(tps, measured)?;
    Some(tps.min(cap_of(tick_rate)))
}

/// The `&` colour code for a TPS.
pub fn tps_color(tps: f64) -> &'static str {
    if tps >= TPS_GOOD {
        "&a"
    } else if tps >= TPS_OK {
        "&e"
    } else {
        "&c"
    }
}

/// The `&` colour code for a milliseconds-per-tick value.
pub fn mspt_color(mspt: f64) -> &'static str {
    if mspt <= MSPT_GOOD {
        "&a"
    } else if mspt <= MSPT_OK {
        "&e"
    } else {
        "&c"
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{registry, val};
    use super::*;
    use crate::snapshot::ServerData;

    fn v(ph: &str) -> Option<String> {
        val(&registry(), ph, None)
    }

    fn with_server(change: impl FnOnce(&mut ServerData)) -> crate::engine::Registry {
        let r = registry();
        let mut s = r.snapshot().server();
        change(&mut s);
        r.snapshot().set_server(s);
        r
    }

    fn with_resources(
        used: Option<u64>,
        limit: Option<u64>,
        cpu: Option<f64>,
        cores: Option<f64>,
    ) -> crate::engine::Registry {
        with_server(|s| {
            s.resources = crate::snapshot::ResourceData {
                memory_used: used,
                memory_limit: limit,
                cpu_used: cpu,
                cpu_cores: cores,
            }
        })
    }

    const MISSING: [&str; 8] = [
        "server_memory_used",
        "server_memory_used_formatted",
        "server_memory_limit",
        "server_memory_limit_formatted",
        "server_memory_percent",
        "server_cpu_used",
        "server_cpu_max",
        "server_cpu_percent",
    ];

    #[test]
    fn resources_are_unresolved_without_a_reading() {
        let r = registry();
        for ph in MISSING {
            assert_eq!(val(&r, ph, None), None, "{ph}");
        }
    }

    #[test]
    fn memory_and_cpu_values() {
        let r = with_resources(Some(3 << 29), Some(4 << 30), Some(1.5), Some(4.0));
        for (ph, want) in [
            ("server_memory_used", "1610612736"),
            ("server_memory_used_formatted", "1.50 GiB"),
            ("server_memory_limit", "4294967296"),
            ("server_memory_limit_formatted", "4.00 GiB"),
            ("server_memory_percent", "37.50"),
            ("server_cpu_used", "1.50"),
            ("server_cpu_max", "4.00"),
            ("server_cpu_percent", "37.50"),
            ("SERVER_Memory_Used_Formatted", "1.50 GiB"),
        ] {
            assert_eq!(val(&r, ph, None).as_deref(), Some(want), "{ph}");
        }
    }

    #[test]
    fn no_memory_limit_keeps_the_usage_and_drops_the_rest() {
        for limit in [None, Some(0)] {
            let r = with_resources(Some(1 << 20), limit, Some(0.0), Some(2.0));
            assert_eq!(
                val(&r, "server_memory_used", None).as_deref(),
                Some("1048576")
            );
            assert_eq!(
                val(&r, "server_memory_used_formatted", None).as_deref(),
                Some("1.00 MiB")
            );
            for ph in [
                "server_memory_limit",
                "server_memory_limit_formatted",
                "server_memory_percent",
            ] {
                assert_eq!(val(&r, ph, None), None, "{ph} {limit:?}");
            }
            assert_eq!(val(&r, "server_cpu_used", None).as_deref(), Some("0.00"));
            assert_eq!(val(&r, "server_cpu_percent", None).as_deref(), Some("0.00"));
        }
    }

    #[test]
    fn cpu_edge_cases() {
        // No core limit: usage alone still resolves, the maximum and the percent do not.
        let r = with_resources(None, None, Some(0.75), None);
        assert_eq!(val(&r, "server_cpu_used", None).as_deref(), Some("0.75"));
        assert_eq!(val(&r, "server_cpu_max", None), None);
        assert_eq!(val(&r, "server_cpu_percent", None), None);
        // A fractional quota and a reading above the quota (not clamped).
        let r = with_resources(None, None, Some(1.0), Some(0.5));
        assert_eq!(val(&r, "server_cpu_max", None).as_deref(), Some("0.50"));
        assert_eq!(
            val(&r, "server_cpu_percent", None).as_deref(),
            Some("200.00")
        );
        // Zero, negative and non-finite figures are treated as unknown.
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let r = with_resources(None, None, Some(1.0), Some(bad));
            assert_eq!(val(&r, "server_cpu_max", None), None, "{bad}");
            assert_eq!(val(&r, "server_cpu_percent", None), None, "{bad}");
        }
        for bad in [-0.5, f64::NAN, f64::INFINITY] {
            let r = with_resources(None, None, Some(bad), Some(2.0));
            assert_eq!(val(&r, "server_cpu_used", None), None, "{bad}");
            assert_eq!(val(&r, "server_cpu_percent", None), None, "{bad}");
        }
    }

    #[test]
    fn huge_and_rounded_memory_values() {
        let r = with_resources(Some(u64::MAX), Some(u64::MAX), None, None);
        assert_eq!(
            val(&r, "server_memory_used", None).as_deref(),
            Some("18446744073709551615")
        );
        assert_eq!(
            val(&r, "server_memory_used_formatted", None).as_deref(),
            Some("16.00 EiB")
        );
        assert_eq!(
            val(&r, "server_memory_percent", None).as_deref(),
            Some("100.00")
        );
        // Rounding moves to the next unit instead of printing 1024.00 MiB.
        let r = with_resources(Some((1 << 30) - 1), Some(1 << 30), None, None);
        assert_eq!(
            val(&r, "server_memory_used_formatted", None).as_deref(),
            Some("1.00 GiB")
        );
        assert_eq!(
            val(&r, "server_memory_percent", None).as_deref(),
            Some("100.00")
        );
        let r = with_resources(Some(1023), Some(3), None, None);
        assert_eq!(
            val(&r, "server_memory_used_formatted", None).as_deref(),
            Some("1023 B")
        );
        assert_eq!(
            val(&r, "server_memory_percent", None).as_deref(),
            Some("34100.00")
        );
    }

    #[test]
    fn resource_keys_do_not_take_parameters() {
        let r = with_resources(Some(1), Some(2), Some(1.0), Some(2.0));
        for ph in [
            "server_memory",
            "server_memory_used_x",
            "server_cpu_",
            "server_cpu_used_1m",
        ] {
            assert_eq!(val(&r, ph, None), None, "{ph}");
        }
    }

    #[test]
    fn counts_and_numbers() {
        assert_eq!(v("server_online").as_deref(), Some("2"));
        assert_eq!(v("server_max_players").as_deref(), Some("20"));
        assert_eq!(v("server_tps").as_deref(), Some("19.88"));
        assert_eq!(v("server_mspt").as_deref(), Some("12.35"));
        assert_eq!(v("server_tick").as_deref(), Some("123456"));
        assert_eq!(v("server_tick_rate").as_deref(), Some("20.00"));
        assert_eq!(v("server_MAX_Players").as_deref(), Some("20"));
        assert_eq!(v("server_motd"), None);
        assert_eq!(v("server_motd_plain"), None);
    }

    fn version_data() -> crate::snapshot::VersionData {
        crate::snapshot::VersionData {
            game: "26.4.1".into(),
            protocol: 779,
            software: "Soulshale".into(),
            software_version: "0.1.0-beta.38".into(),
        }
    }

    #[test]
    fn sdk_version_placeholders() {
        let r = with_server(|s| s.version = Some(version_data()));
        for (ph, want) in [
            ("server_version", "26.4.1"),
            ("server_version_name", "26.4.1"),
            ("server_VERSION", "26.4.1"),
            ("server_game_version", "26.4.1"),
            ("server_name", "Soulshale"),
            ("server_software", "Soulshale"),
            ("server_software_version", "0.1.0-beta.38"),
            ("server_protocol", "779"),
        ] {
            assert_eq!(val(&r, ph, None).as_deref(), Some(want), "{ph}");
        }
    }

    #[test]
    fn sdk_version_beats_the_table_and_the_override_beats_the_sdk() {
        // The SDK protocol wins over a cached older one; the name is the SDK's, not the table's.
        let r = with_server(|s| {
            s.protocol = Some(1);
            s.version = Some(version_data());
        });
        assert_eq!(val(&r, "server_protocol", None).as_deref(), Some("779"));
        assert_eq!(val(&r, "server_version", None).as_deref(), Some("26.4.1"));
        let mut settings = crate::settings::Settings::default();
        settings.server.version_name = "9.9".into();
        r.set_settings(settings);
        assert_eq!(val(&r, "server_version", None).as_deref(), Some("9.9"));
        // The explicit game version is never overridden.
        assert_eq!(
            val(&r, "server_game_version", None).as_deref(),
            Some("26.4.1")
        );
    }

    #[test]
    fn version_without_sdk_data_falls_back() {
        for ph in [
            "server_game_version",
            "server_name",
            "server_software",
            "server_software_version",
        ] {
            assert_eq!(v(ph), None, "{ph}");
        }
        assert_eq!(v("server_version").as_deref(), Some("unknown"));
        let r = with_server(|s| s.protocol = Some(779));
        assert_eq!(val(&r, "server_version", None).as_deref(), Some("26.4.1"));
        // An empty game name from the host does not hide the table.
        let r = with_server(|s| {
            s.protocol = Some(779);
            s.version = Some(crate::snapshot::VersionData::default());
        });
        assert_eq!(val(&r, "server_version", None).as_deref(), Some("26.4.1"));
        assert_eq!(val(&r, "server_name", None).as_deref(), Some(""));
    }

    #[test]
    fn motd_placeholders() {
        let r = with_server(|s| {
            s.motd = Some("&6Hello &lWorld".into());
            s.motd_plain = Some("Hello World".into());
        });
        assert_eq!(
            val(&r, "server_motd", None).as_deref(),
            Some("&6Hello &lWorld")
        );
        assert_eq!(
            val(&r, "server_MOTD_Plain", None).as_deref(),
            Some("Hello World")
        );
        let r = with_server(|s| {
            s.motd = Some(String::new());
            s.motd_plain = Some(String::new());
        });
        assert_eq!(val(&r, "server_motd", None).as_deref(), Some(""));
        assert_eq!(val(&r, "server_motd_plain", None).as_deref(), Some(""));
        let r = with_server(|s| s.motd = Some("a\nb".into()));
        assert_eq!(val(&r, "server_motd", None).as_deref(), Some("a\nb"));
        assert_eq!(val(&r, "server_motd_plain", None), None);
        assert_eq!(v("server_motd_"), None);
        assert_eq!(v("server_motd_x"), None);
    }

    #[test]
    fn new_names_are_listed() {
        let list = ServerExpansion.placeholders();
        for p in [
            "%server_motd_plain%",
            "%server_game_version%",
            "%server_name%",
            "%server_software%",
            "%server_software_version%",
        ] {
            assert!(list.iter().any(|x| x == p), "{p}");
        }
    }

    #[test]
    fn protocol_and_version() {
        assert_eq!(v("server_protocol"), None);
        assert_eq!(v("server_version").as_deref(), Some("unknown"));
        assert_eq!(v("server_version_name").as_deref(), Some("unknown"));
        let r = with_server(|s| s.protocol = Some(12345));
        assert_eq!(val(&r, "server_protocol", None).as_deref(), Some("12345"));
        assert_eq!(val(&r, "server_VERSION", None).as_deref(), Some("unknown"));
    }

    #[test]
    fn version_override_wins() {
        let r = with_server(|s| s.protocol = Some(1));
        let mut settings = crate::settings::Settings::default();
        settings.server.version_name = "9.9".into();
        r.set_settings(settings);
        assert_eq!(val(&r, "server_version", None).as_deref(), Some("9.9"));
        assert_eq!(val(&r, "server_version_name", None).as_deref(), Some("9.9"));
    }

    #[test]
    fn version_placeholders_are_listed() {
        let list = ServerExpansion.placeholders();
        for p in [
            "%server_protocol%",
            "%server_version%",
            "%server_version_name%",
        ] {
            assert!(list.iter().any(|x| x == p), "{p} in {list:?}");
        }
    }

    #[test]
    fn tps_colors() {
        for (tps, text) in [
            (20.0, "&a20.00"),
            (18.0, "&a18.00"),
            (17.99, "&e17.99"),
            (15.0, "&e15.00"),
            (14.99, "&c14.99"),
            (0.0, "&c0.00"),
            (25.0, "&a20.00"),
        ] {
            let r = with_server(|s| s.tps = tps);
            assert_eq!(val(&r, "server_tps_colored", None).as_deref(), Some(text));
        }
    }

    #[test]
    fn mspt_colors() {
        for (mspt, text) in [
            (10.0, "&a10.00"),
            (40.0, "&a40.00"),
            (45.0, "&e45.00"),
            (50.0, "&e50.00"),
            (50.5, "&c50.50"),
        ] {
            let r = with_server(|s| s.mspt = mspt);
            assert_eq!(val(&r, "server_mspt_colored", None).as_deref(), Some(text));
        }
    }

    #[test]
    fn extreme_tps_values() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0] {
            let r = with_server(|s| {
                s.tps = bad;
                s.mspt = bad;
            });
            for ph in [
                "server_tps",
                "server_tps_colored",
                "server_mspt",
                "server_mspt_colored",
            ] {
                assert_eq!(val(&r, ph, None), None, "{ph} {bad}");
            }
        }
        // A zero or broken tick rate falls back to the 20 TPS cap.
        let r = with_server(|s| {
            s.tick_rate = f64::NAN;
            s.tps = 1e9;
        });
        assert_eq!(val(&r, "server_tps", None).as_deref(), Some("20.00"));
        // A faster tick rate lifts the cap.
        let r = with_server(|s| {
            s.tick_rate = 40.0;
            s.tps = 30.0;
        });
        assert_eq!(val(&r, "server_tps", None).as_deref(), Some("30.00"));
    }

    #[test]
    fn unmeasured_server_has_no_tps() {
        let r = with_server(|s| s.refreshed_at_ms = 0);
        for ph in [
            "server_tps",
            "server_mspt",
            "server_tick",
            "server_tick_rate",
        ] {
            assert_eq!(val(&r, ph, None), None, "{ph}");
        }
        assert_eq!(val(&r, "server_online", None).as_deref(), Some("2"));
    }

    #[test]
    fn uptime() {
        let now = crate::engine::expansion::now_ms();
        let r = with_server(|s| s.started_at_ms = now - 90_061_000);
        let up = val(&r, "server_uptime", None).expect("uptime");
        assert!(up.starts_with("1d 1h 1m"), "{up}");
        let ms: i64 = val(&r, "server_uptime_ms", None)
            .and_then(|s| s.parse().ok())
            .expect("ms");
        assert!((90_061_000..90_070_000).contains(&ms), "{ms}");
        let secs: i64 = val(&r, "server_uptime_seconds", None)
            .and_then(|s| s.parse().ok())
            .expect("s");
        assert!((90_061..90_070).contains(&secs));
        let r = with_server(|s| s.started_at_ms = now + 10_000_000);
        assert_eq!(val(&r, "server_uptime", None).as_deref(), Some("0s"));
        assert_eq!(val(&r, "server_uptime_ms", None).as_deref(), Some("0"));
        let r = with_server(|s| s.started_at_ms = i64::MIN);
        assert!(val(&r, "server_uptime", None).is_some());
        assert_eq!(v("server_started").as_deref(), Some("1970-01-01 00:00:01"));
        assert_eq!(v("server_started_ms").as_deref(), Some("1000"));
    }

    #[test]
    fn online_per_world() {
        assert_eq!(v("server_online_World").as_deref(), Some("1"));
        assert_eq!(v("server_online_world").as_deref(), Some("1"));
        assert_eq!(v("server_online_*Welt_Nether*").as_deref(), Some("1"));
        assert_eq!(v("server_online_Welt_Nether").as_deref(), Some("1"));
        assert_eq!(v("server_online_Überwelt").as_deref(), Some("0"));
        assert_eq!(v("server_online_missing"), None);
        assert_eq!(v("server_online_"), None);
        assert_eq!(v("server_online_**"), None);
    }

    #[test]
    fn time_patterns() {
        let now = v("server_time").expect("time");
        assert_eq!(now.len(), 19, "{now}");
        let year = v("server_time_yyyy").expect("year");
        assert!(
            year.len() == 4 && year.chars().all(|c| c.is_ascii_digit()),
            "{year}"
        );
        assert_eq!(v("server_time_'x'").as_deref(), Some("x"));
        assert_eq!(v("server_time_"), None);
        assert_eq!(v("server_TIME_yyyy").map(|y| y.len()), Some(4));
    }

    #[test]
    fn unknown_and_malformed() {
        for ph in [
            "server",
            "server_",
            "server_nope",
            "server_tps_",
            "server_tps_1",
            "server__tps",
            "server_online__",
        ] {
            assert_eq!(v(ph), None, "{ph}");
        }
    }

    fn win(tps: f64, mean: f64, median: f64, p95: f64, min: f64, max: f64) -> TickWindow {
        TickWindow {
            tps,
            mean,
            median,
            p95,
            min,
            max,
        }
    }

    fn with_windows(one: Option<TickWindow>, five: Option<TickWindow>) -> crate::engine::Registry {
        with_server(|s| {
            s.window_1m = one;
            s.window_5m = five;
        })
    }

    #[test]
    fn window_values_by_window_and_stat() {
        let r = with_windows(
            Some(win(19.5, 20.1, 19.2, 33.333, 1.5, 61.999)),
            Some(win(17.25, 30.0, 28.0, 45.5, 0.5, 120.0)),
        );
        for (ph, want) in [
            ("server_tps_1m", "19.50"),
            ("server_tps_5m", "17.25"),
            ("server_mspt_mean", "20.10"),
            ("server_mspt_median", "19.20"),
            ("server_mspt_p95", "33.33"),
            ("server_mspt_min", "1.50"),
            ("server_mspt_max", "62.00"),
            ("server_mspt_mean_1m", "20.10"),
            ("server_mspt_median_1m", "19.20"),
            ("server_mspt_p95_1m", "33.33"),
            ("server_mspt_min_1m", "1.50"),
            ("server_mspt_max_1m", "62.00"),
            ("server_mspt_mean_5m", "30.00"),
            ("server_mspt_median_5m", "28.00"),
            ("server_mspt_p95_5m", "45.50"),
            ("server_mspt_min_5m", "0.50"),
            ("server_mspt_max_5m", "120.00"),
            // Keywords ignore case.
            ("server_TPS_5M", "17.25"),
            ("server_Mspt_Max_5m", "120.00"),
        ] {
            assert_eq!(val(&r, ph, None).as_deref(), Some(want), "{ph}");
        }
        // The 100-tick figures are not touched.
        assert_eq!(val(&r, "server_tps", None).as_deref(), Some("19.88"));
        assert_eq!(val(&r, "server_mspt", None).as_deref(), Some("12.35"));
    }

    #[test]
    fn window_values_honour_the_number_of_decimals() {
        let r = with_windows(Some(win(19.5, 20.1, 19.2, 33.333, 1.5, 61.999)), None);
        let mut settings = crate::settings::Settings::default();
        settings.format.number_decimals = 0;
        r.set_settings(settings.clone());
        assert_eq!(val(&r, "server_tps_1m", None).as_deref(), Some("20"));
        assert_eq!(val(&r, "server_mspt_max", None).as_deref(), Some("62"));
        settings.format.number_decimals = 3;
        r.set_settings(settings);
        assert_eq!(val(&r, "server_mspt_p95", None).as_deref(), Some("33.333"));
    }

    #[test]
    fn unmeasured_windows_are_unresolved() {
        let all = [
            "server_tps_1m",
            "server_tps_5m",
            "server_tps_1m_colored",
            "server_tps_5m_colored",
            "server_mspt_mean",
            "server_mspt_median_5m",
            "server_mspt_p95_1m",
            "server_mspt_min",
            "server_mspt_max_5m_colored",
        ];
        // No window at all (too few ticks ran, the read failed, or no refresh yet).
        let r = with_windows(None, None);
        for ph in all {
            assert_eq!(val(&r, ph, None), None, "{ph}");
        }
        // Only the minute is known: the five minutes stay unresolved.
        let r = with_windows(Some(win(20.0, 5.0, 5.0, 6.0, 4.0, 9.0)), None);
        assert!(val(&r, "server_tps_1m", None).is_some());
        assert!(val(&r, "server_mspt_max_1m_colored", None).is_some());
        for ph in [
            "server_tps_5m",
            "server_tps_5m_colored",
            "server_mspt_max_5m",
        ] {
            assert_eq!(val(&r, ph, None), None, "{ph}");
        }
        // Before the first refresh nothing is measured, even with a window set.
        let r = with_server(|s| {
            s.refreshed_at_ms = 0;
            s.window_1m = Some(win(20.0, 5.0, 5.0, 6.0, 4.0, 9.0));
            s.window_5m = s.window_1m;
        });
        for ph in all {
            assert_eq!(val(&r, ph, None), None, "{ph}");
        }
    }

    #[test]
    fn broken_window_figures_are_unresolved() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -0.5] {
            let r = with_windows(
                Some(win(bad, bad, bad, bad, bad, bad)),
                Some(win(bad, bad, bad, bad, bad, bad)),
            );
            for ph in [
                "server_tps_1m",
                "server_tps_5m_colored",
                "server_mspt_mean",
                "server_mspt_median_5m",
                "server_mspt_p95",
                "server_mspt_min_5m_colored",
                "server_mspt_max",
            ] {
                assert_eq!(val(&r, ph, None), None, "{ph} {bad}");
            }
        }
        // One broken figure only hides that figure.
        let r = with_windows(Some(win(20.0, f64::NAN, 5.0, 6.0, 4.0, 9.0)), None);
        assert_eq!(val(&r, "server_mspt_mean", None), None);
        assert_eq!(val(&r, "server_mspt_median", None).as_deref(), Some("5.00"));
        assert_eq!(val(&r, "server_tps_1m", None).as_deref(), Some("20.00"));
    }

    #[test]
    fn window_tps_is_capped_at_the_tick_rate() {
        let r = with_windows(Some(win(25.0, 1.0, 1.0, 1.0, 1.0, 1.0)), None);
        assert_eq!(val(&r, "server_tps_1m", None).as_deref(), Some("20.00"));
        assert_eq!(
            val(&r, "server_tps_1m_colored", None).as_deref(),
            Some("&a20.00")
        );
        let r = with_server(|s| {
            s.tick_rate = 40.0;
            s.window_1m = Some(win(30.0, 1.0, 1.0, 1.0, 1.0, 1.0));
        });
        assert_eq!(val(&r, "server_tps_1m", None).as_deref(), Some("30.00"));
        // A broken tick rate falls back to 20.
        let r = with_server(|s| {
            s.tick_rate = f64::NAN;
            s.window_1m = Some(win(1e9, 1.0, 1.0, 1.0, 1.0, 1.0));
        });
        assert_eq!(val(&r, "server_tps_1m", None).as_deref(), Some("20.00"));
        // Zero is a real (bad) measurement, not a missing one.
        let r = with_windows(Some(win(0.0, 0.0, 0.0, 0.0, 0.0, 0.0)), None);
        assert_eq!(val(&r, "server_tps_1m", None).as_deref(), Some("0.00"));
        assert_eq!(
            val(&r, "server_tps_1m_colored", None).as_deref(),
            Some("&c0.00")
        );
    }

    #[test]
    fn window_tps_colors_use_the_tps_thresholds() {
        for (tps, text) in [
            (20.0, "&a20.00"),
            (18.0, "&a18.00"),
            (17.99, "&e17.99"),
            (15.0, "&e15.00"),
            (14.99, "&c14.99"),
            (25.0, "&a20.00"),
        ] {
            let r = with_windows(
                Some(win(tps, 1.0, 1.0, 1.0, 1.0, 1.0)),
                Some(win(tps, 1.0, 1.0, 1.0, 1.0, 1.0)),
            );
            assert_eq!(
                val(&r, "server_tps_1m_colored", None).as_deref(),
                Some(text)
            );
            assert_eq!(
                val(&r, "server_tps_5m_colored", None).as_deref(),
                Some(text)
            );
            assert_eq!(
                val(&r, "server_TPS_5M_COLORED", None).as_deref(),
                Some(text)
            );
        }
    }

    #[test]
    fn window_mspt_colors_use_the_mspt_thresholds() {
        for (ms, text) in [
            (0.0, "&a0.00"),
            (40.0, "&a40.00"),
            (40.01, "&e40.01"),
            (50.0, "&e50.00"),
            (50.01, "&c50.01"),
            (900.0, "&c900.00"),
        ] {
            let w = win(20.0, ms, ms, ms, ms, ms);
            let r = with_windows(Some(w), Some(w));
            for stat in ["mean", "median", "p95", "min", "max"] {
                for ph in [
                    format!("server_mspt_{stat}_colored"),
                    format!("server_mspt_{stat}_1m_colored"),
                    format!("server_mspt_{stat}_5m_colored"),
                ] {
                    assert_eq!(val(&r, &ph, None).as_deref(), Some(text), "{ph}");
                }
            }
        }
    }

    #[test]
    fn window_keys_that_do_not_exist() {
        let r = with_windows(
            Some(win(20.0, 5.0, 5.0, 6.0, 4.0, 9.0)),
            Some(win(20.0, 5.0, 5.0, 6.0, 4.0, 9.0)),
        );
        for ph in [
            "server_tps_",
            "server_tps_1",
            "server_tps_1h",
            "server_tps_15m",
            "server_tps_10m",
            "server_tps_0m",
            "server_tps_1m_",
            "server_tps_1m_color",
            "server_tps_1m_colored_",
            "server_tps_1m_colored_x",
            "server_tps_colored_1m",
            "server_tps_1m_5m",
            "server_mspt_",
            "server_mspt_avg",
            "server_mspt_p99",
            "server_mspt_max_",
            "server_mspt_max_10m",
            "server_mspt_max_1m_5m",
            "server_mspt_max_colored_1m",
            "server_mspt_max_colored_colored",
            "server_mspt_max_1m_colored_x",
            "server_mspt_1m",
            "server_mspt_colored_x",
            "server_mspt_max__colored",
        ] {
            assert_eq!(val(&r, ph, None), None, "{ph}");
        }
    }

    #[test]
    fn window_keys_parse() {
        let k = |key| parse_window_key(key);
        assert_eq!(
            k("tps_1m"),
            Some(WindowKey {
                stat: Stat::Tps,
                five_minutes: false,
                colored: false
            })
        );
        assert_eq!(
            k("tps_5m_colored"),
            Some(WindowKey {
                stat: Stat::Tps,
                five_minutes: true,
                colored: true
            })
        );
        assert_eq!(
            k("mspt_p95"),
            Some(WindowKey {
                stat: Stat::P95,
                five_minutes: false,
                colored: false
            })
        );
        assert_eq!(
            k("mspt_min_5m"),
            Some(WindowKey {
                stat: Stat::Min,
                five_minutes: true,
                colored: false
            })
        );
        assert_eq!(
            k("mspt_max_colored"),
            Some(WindowKey {
                stat: Stat::Max,
                five_minutes: false,
                colored: true
            })
        );
        assert_eq!(k("tps"), None);
        assert_eq!(k(""), None);
        assert_eq!(k("online"), None);
    }

    #[test]
    fn window_placeholders_are_listed() {
        let list = ServerExpansion.placeholders();
        for p in [
            "%server_tps_1m%",
            "%server_tps_5m%",
            "%server_tps_1m_colored%",
            "%server_tps_5m_colored%",
            "%server_mspt_mean%",
            "%server_mspt_median%",
            "%server_mspt_p95%",
            "%server_mspt_min%",
            "%server_mspt_max%",
        ] {
            assert!(list.iter().any(|x| x == p), "{p}");
        }
    }

    #[test]
    fn colors_are_pure_functions() {
        assert_eq!(tps_color(f64::NAN), "&c");
        assert_eq!(mspt_color(f64::NAN), "&c");
    }
}
