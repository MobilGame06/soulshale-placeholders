//! The `server` expansion: online count, TPS, MSPT, version, MOTD, uptime and per-world counts.

use crate::engine::{Context, Expansion, format};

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
    "tick",
    "tick_rate",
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
        "Server numbers: online players, TPS, MSPT, ticks, MOTD, game version, software, protocol, uptime and the date."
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
            _ => return None,
        };
        Some(out)
    }
}

fn finite_measured(value: f64, measured: bool) -> Option<f64> {
    (measured && value.is_finite() && value >= 0.0).then_some(value)
}

/// A TPS is never shown above the tick rate (a catch-up burst can report more).
fn clamp_tps(tps: f64, tick_rate: f64, measured: bool) -> Option<f64> {
    let tps = finite_measured(tps, measured)?;
    let cap = if tick_rate.is_finite() && tick_rate > 0.0 {
        tick_rate
    } else {
        20.0
    };
    Some(tps.min(cap))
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
            software_version: "0.1.0-beta.37".into(),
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
            ("server_software_version", "0.1.0-beta.37"),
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

    #[test]
    fn colors_are_pure_functions() {
        assert_eq!(tps_color(f64::NAN), "&c");
        assert_eq!(mspt_color(f64::NAN), "&c");
    }
}
