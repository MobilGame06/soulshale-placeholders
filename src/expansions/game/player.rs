//! The `player` expansion: the player the text is for, read from the snapshot.

use super::{AUTHOR, VERSION, after_key, clock_12, clock_24, listing};
use crate::engine::{Context, Expansion, format};

/// Ping up to this value (ms) is green in `colored_ping`.
pub const PING_GOOD_MS: i32 = 75;
/// Ping up to this value (ms) is yellow in `colored_ping`, above it red.
pub const PING_OK_MS: i32 = 150;
/// A first join this close to the current join counts as "new" (`has_played_before` false).
pub const NEW_PLAYER_WINDOW_MS: i64 = 60_000;

const KEYS: &[&str] = &[
    "name",
    "displayname",
    "uuid",
    "online",
    "ping",
    "ping_<player>",
    "colored_ping",
    "gamemode",
    "gamemode_id",
    "world",
    "world_type",
    "dimension",
    "x",
    "y",
    "z",
    "blockx",
    "blocky",
    "blockz",
    "x_rounded",
    "y_rounded",
    "z_rounded",
    "x_exact",
    "y_exact",
    "z_exact",
    "yaw",
    "pitch",
    "direction",
    "direction_short",
    "direction_xz",
    "facing",
    "is_op",
    "op_level",
    "is_alive",
    "is_spectator",
    "locale",
    "locale_short",
    "locale_country",
    "has_played_before",
    "first_played",
    "first_played_formatted",
    "first_join_date",
    "last_played",
    "last_played_formatted",
    "last_join_date",
    "join_time",
    "join_ms",
    "session_time",
    "session_seconds",
    "session_minutes",
    "session_ms",
    "time",
    "world_time_12",
    "world_time_24",
];

/// `%player_...%`.
pub struct PlayerExpansion;

impl Expansion for PlayerExpansion {
    fn identifier(&self) -> &str {
        "player"
    }
    fn author(&self) -> &str {
        AUTHOR
    }
    fn version(&self) -> &str {
        VERSION
    }
    fn description(&self) -> &str {
        "The player the text is for: name, ping, game mode, position, world, locale, play times."
    }
    fn placeholders(&self) -> Vec<String> {
        listing("player", KEYS)
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        let snapshot = cx.snapshot();
        if let Some(name) = after_key(params, "ping") {
            return snapshot.player_by_name(name).map(|p| p.ping.to_string());
        }
        let key = params.to_ascii_lowercase();
        let uuid = cx.player?;
        let data = snapshot.player(uuid);
        if key == "online" {
            return Some(cx.bool_text(data.is_some()));
        }
        let p = data?;
        let settings = cx.settings();
        let decimals = settings.format.number_decimals;
        let date = |ms: i64| {
            format::date(
                ms,
                &settings.format.date_format,
                settings.format.utc_offset_minutes,
            )
        };
        let world_ticks = || {
            p.world
                .as_deref()
                .and_then(|w| snapshot.world(w))
                .map(|w| w.time)
        };
        let session_ms = || cx.now_ms().saturating_sub(p.joined_at_ms).max(0);
        let out = match key.as_str() {
            "name" => p.name.clone(),
            "displayname" | "display_name" => p.display_name.clone(),
            "uuid" => hyphenated(p.id()),
            "ping" => p.ping.to_string(),
            "colored_ping" => {
                let color = if p.ping <= PING_GOOD_MS {
                    "&a"
                } else if p.ping <= PING_OK_MS {
                    "&e"
                } else {
                    "&c"
                };
                format!("{color}{}", p.ping)
            }
            "gamemode" => p.game_mode_name().to_owned(),
            "gamemode_id" => p.game_mode.to_string(),
            "world" => p.world.clone()?,
            "world_type" => world_type(p.dimension.as_deref()?).to_owned(),
            "dimension" => p.dimension.clone()?,
            "x" | "blockx" => block(p.x)?,
            "y" | "blocky" => block(p.y)?,
            "z" | "blockz" => block(p.z)?,
            "x_rounded" => rounded(p.x)?,
            "y_rounded" => rounded(p.y)?,
            "z_rounded" => rounded(p.z)?,
            "x_exact" => exact(p.x, decimals)?,
            "y_exact" => exact(p.y, decimals)?,
            "z_exact" => exact(p.z, decimals)?,
            "yaw" => finite(f64::from(p.yaw), decimals)?,
            "pitch" => finite(f64::from(p.pitch), decimals)?,
            "direction" | "facing" => direction(p.yaw)?.0.to_owned(),
            "direction_short" => direction(p.yaw)?.1.to_owned(),
            "direction_xz" => direction_xz(p.yaw)?,
            "is_op" => cx.bool_text(p.is_op()),
            "op_level" => p.op_level.to_string(),
            "is_alive" => cx.bool_text(p.alive),
            "is_spectator" => cx.bool_text(p.spectator),
            "locale" => p.locale.clone()?,
            "locale_short" => locale_parts(p.locale.as_deref()?).0,
            "locale_country" => locale_parts(p.locale.as_deref()?).1?,
            "has_played_before" => {
                let first = p.first_played?;
                cx.bool_text(first < p.joined_at_ms.saturating_sub(NEW_PLAYER_WINDOW_MS))
            }
            "first_played" => p.first_played?.to_string(),
            "first_played_formatted" | "first_join_date" | "first_join" => date(p.first_played?),
            "last_played" => p.last_played?.to_string(),
            "last_played_formatted" | "last_join_date" | "last_join" => date(p.last_played?),
            "join_time" => date(p.joined_at_ms),
            "join_ms" => p.joined_at_ms.to_string(),
            "session_time" => format::duration_ms(session_ms(), 0),
            "session_seconds" => (session_ms() / 1000).to_string(),
            "session_minutes" => (session_ms() / 60_000).to_string(),
            "session_ms" => session_ms().to_string(),
            "time" => world_ticks()?.to_string(),
            "world_time_12" => clock_12(world_ticks()?),
            "world_time_24" => clock_24(world_ticks()?),
            _ => return None,
        };
        Some(out)
    }
}

/// A UUID as 8-4-4-4-12 lower-case hex.
fn hyphenated(id: u128) -> String {
    let hex = format!("{id:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// The block coordinate (floor) of a position component.
fn block(v: f64) -> Option<String> {
    v.is_finite().then(|| (v.floor() as i64).to_string())
}

fn rounded(v: f64) -> Option<String> {
    v.is_finite().then(|| (v.round() as i64).to_string())
}

fn exact(v: f64, decimals: usize) -> Option<String> {
    finite(v, decimals)
}

fn finite(v: f64, decimals: usize) -> Option<String> {
    v.is_finite().then(|| format::number(v, decimals, false))
}

/// `NORMAL`-style environment of a dimension key, lower case.
fn world_type(dimension: &str) -> &'static str {
    match dimension {
        "minecraft:overworld" => "normal",
        "minecraft:the_nether" => "nether",
        "minecraft:the_end" => "the_end",
        _ => "custom",
    }
}

/// The eight-way facing of a yaw: `("North East", "NE")`. Yaw 0 looks south, 90 west, 180
/// north, 270 east (Minecraft). `None` for NaN or infinity.
fn direction(yaw: f32) -> Option<(&'static str, &'static str)> {
    if !yaw.is_finite() {
        return None;
    }
    const NAMES: [(&str, &str); 8] = [
        ("South", "S"),
        ("South West", "SW"),
        ("West", "W"),
        ("North West", "NW"),
        ("North", "N"),
        ("North East", "NE"),
        ("East", "E"),
        ("South East", "SE"),
    ];
    let normalized = f64::from(yaw).rem_euclid(360.0);
    let index = ((normalized + 22.5) / 45.0).floor() as usize % 8;
    Some(NAMES[index])
}

/// The four-way facing with its axis, like PlaceholderAPI: `North (-Z)`.
fn direction_xz(yaw: f32) -> Option<String> {
    if !yaw.is_finite() {
        return None;
    }
    let normalized = f64::from(yaw).rem_euclid(360.0);
    let text = match ((normalized + 45.0) / 90.0).floor() as usize % 4 {
        0 => "South (+Z)",
        1 => "West (-X)",
        2 => "North (-Z)",
        _ => "East (+X)",
    };
    Some(text.to_owned())
}

/// `en_us` into (`en`, `Some("US")`).
fn locale_parts(locale: &str) -> (String, Option<String>) {
    let mut parts = locale.splitn(2, ['_', '-']);
    let language = parts.next().unwrap_or("").to_ascii_lowercase();
    let country = parts
        .next()
        .filter(|c| !c.is_empty())
        .map(str::to_ascii_uppercase);
    (language, country)
}

#[cfg(test)]
mod tests {
    use super::super::testing::{registry, val};
    use super::*;

    fn v(ph: &str) -> Option<String> {
        val(&registry(), ph, Some(1))
    }

    #[test]
    fn basics() {
        assert_eq!(v("player_name").as_deref(), Some("Steve"));
        assert_eq!(v("player_NAME").as_deref(), Some("Steve"));
        assert_eq!(v("player_displayname").as_deref(), Some("Steve"));
        assert_eq!(
            v("player_uuid").as_deref(),
            Some("00000000-0000-0000-0000-000000000001")
        );
        assert_eq!(v("player_ping").as_deref(), Some("42"));
        assert_eq!(v("player_colored_ping").as_deref(), Some("&a42"));
        assert_eq!(v("player_gamemode").as_deref(), Some("creative"));
        assert_eq!(v("player_gamemode_id").as_deref(), Some("1"));
        assert_eq!(v("player_is_op").as_deref(), Some("yes"));
        assert_eq!(v("player_op_level").as_deref(), Some("4"));
        assert_eq!(v("player_is_alive").as_deref(), Some("yes"));
        assert_eq!(v("player_is_spectator").as_deref(), Some("no"));
    }

    #[test]
    fn ping_of_another_player_needs_no_own_player() {
        let r = registry();
        assert_eq!(val(&r, "player_ping_alex", None).as_deref(), Some("0"));
        assert_eq!(val(&r, "player_ping_STEVE", Some(2)).as_deref(), Some("42"));
        assert_eq!(val(&r, "player_ping_nobody", Some(1)), None);
    }

    #[test]
    fn colored_ping_thresholds() {
        let r = registry();
        for (ping, text) in [
            (0, "&a0"),
            (75, "&a75"),
            (76, "&e76"),
            (150, "&e150"),
            (151, "&c151"),
            (i32::MAX, "&c2147483647"),
            (-5, "&a-5"),
        ] {
            r.snapshot()
                .update_player(super::super::testing::uuid(1), |p| p.ping = ping);
            assert_eq!(
                val(&r, "player_colored_ping", Some(1)).as_deref(),
                Some(text)
            );
        }
        r.snapshot()
            .update_player(super::super::testing::uuid(1), |p| p.ping = i32::MAX);
        assert_eq!(
            val(&r, "player_ping", Some(1)).as_deref(),
            Some("2147483647")
        );
    }

    #[test]
    fn world_and_dimension() {
        assert_eq!(v("player_world").as_deref(), Some("World"));
        assert_eq!(
            v("player_dimension").as_deref(),
            Some("minecraft:overworld")
        );
        assert_eq!(v("player_world_type").as_deref(), Some("normal"));
        assert_eq!(
            val(&registry(), "player_world", Some(2)).as_deref(),
            Some("Welt_Nether")
        );
        // Alex has no dimension in the snapshot.
        assert_eq!(val(&registry(), "player_dimension", Some(2)), None);
    }

    #[test]
    fn coordinates() {
        assert_eq!(v("player_x").as_deref(), Some("10"));
        assert_eq!(v("player_z").as_deref(), Some("-4"));
        assert_eq!(v("player_blockz").as_deref(), Some("-4"));
        assert_eq!(v("player_y").as_deref(), Some("64"));
        assert_eq!(v("player_x_rounded").as_deref(), Some("11"));
        assert_eq!(v("player_z_rounded").as_deref(), Some("-3"));
        assert_eq!(v("player_x_exact").as_deref(), Some("10.70"));
        assert_eq!(v("player_yaw").as_deref(), Some("90.00"));
        assert_eq!(v("player_pitch").as_deref(), Some("-12.50"));
    }

    #[test]
    fn non_finite_coordinates_are_unknown() {
        let r = registry();
        r.snapshot()
            .update_player(super::super::testing::uuid(1), |p| {
                p.x = f64::NAN;
                p.y = f64::INFINITY;
                p.yaw = f32::NAN;
            });
        for ph in [
            "player_x",
            "player_y",
            "player_x_exact",
            "player_x_rounded",
            "player_yaw",
            "player_direction",
            "player_direction_xz",
            "player_direction_short",
        ] {
            assert_eq!(val(&r, ph, Some(1)), None, "{ph}");
        }
        assert_eq!(val(&r, "player_z", Some(1)).as_deref(), Some("-4"));
    }

    #[test]
    fn directions() {
        for (yaw, full, short, xz) in [
            (0.0, "South", "S", "South (+Z)"),
            (45.0, "South West", "SW", "West (-X)"),
            (90.0, "West", "W", "West (-X)"),
            (180.0, "North", "N", "North (-Z)"),
            (-90.0, "East", "E", "East (+X)"),
            (270.0, "East", "E", "East (+X)"),
            (315.0, "South East", "SE", "South (+Z)"),
            (360.0, "South", "S", "South (+Z)"),
            (-720.0, "South", "S", "South (+Z)"),
            (22.4, "South", "S", "South (+Z)"),
            (22.5, "South West", "SW", "South (+Z)"),
            (225.0, "North East", "NE", "East (+X)"),
        ] {
            assert_eq!(direction(yaw), Some((full, short)), "yaw {yaw}");
            assert_eq!(direction_xz(yaw).as_deref(), Some(xz), "xz {yaw}");
        }
        assert_eq!(v("player_direction").as_deref(), Some("West"));
        assert_eq!(v("player_facing").as_deref(), Some("West"));
        assert_eq!(v("player_direction_short").as_deref(), Some("W"));
    }

    #[test]
    fn locale() {
        assert_eq!(v("player_locale").as_deref(), Some("de_de"));
        assert_eq!(v("player_locale_short").as_deref(), Some("de"));
        assert_eq!(v("player_locale_country").as_deref(), Some("DE"));
        assert_eq!(val(&registry(), "player_locale", Some(2)), None);
        assert_eq!(locale_parts("pt-br"), ("pt".into(), Some("BR".into())));
        assert_eq!(locale_parts("tlh"), ("tlh".into(), None));
        assert_eq!(locale_parts("en_"), ("en".into(), None));
    }

    #[test]
    fn times_and_formatting() {
        assert_eq!(v("player_first_played").as_deref(), Some("1700000000000"));
        assert_eq!(
            v("player_first_played_formatted").as_deref(),
            Some("2023-11-14 22:13:20")
        );
        assert_eq!(
            v("player_last_join_date").as_deref(),
            Some("2023-11-16 02:00:00")
        );
        assert_eq!(v("player_has_played_before").as_deref(), Some("yes"));
        assert_eq!(
            v("player_join_time").as_deref(),
            Some("2023-11-17 05:46:40")
        );
        // Alex never saved data: unknown, not "no".
        assert_eq!(val(&registry(), "player_has_played_before", Some(2)), None);
        assert_eq!(val(&registry(), "player_first_played", Some(2)), None);
    }

    #[test]
    fn new_player_has_not_played_before() {
        let r = registry();
        r.snapshot()
            .update_player(super::super::testing::uuid(1), |p| {
                p.first_played = Some(p.joined_at_ms - 5)
            });
        assert_eq!(
            val(&r, "player_has_played_before", Some(1)).as_deref(),
            Some("no")
        );
    }

    #[test]
    fn session() {
        let r = registry();
        let now = crate::engine::expansion::now_ms();
        r.snapshot()
            .update_player(super::super::testing::uuid(1), |p| {
                p.joined_at_ms = now - 3_725_000
            });
        let secs: i64 = val(&r, "player_session_seconds", Some(1))
            .and_then(|s| s.parse().ok())
            .expect("seconds");
        assert!((3725..=3730).contains(&secs), "{secs}");
        assert!(val(&r, "player_session_time", Some(1)).is_some_and(|s| s.starts_with("1h 2m")));
        // Joined in the future (clock skew) is zero, never negative.
        r.snapshot()
            .update_player(super::super::testing::uuid(1), |p| {
                p.joined_at_ms = now + 1_000_000
            });
        assert_eq!(val(&r, "player_session_ms", Some(1)).as_deref(), Some("0"));
        assert_eq!(
            val(&r, "player_session_time", Some(1)).as_deref(),
            Some("0s")
        );
    }

    #[test]
    fn world_clock() {
        assert_eq!(v("player_time").as_deref(), Some("6000"));
        assert_eq!(v("player_world_time_24").as_deref(), Some("12:00"));
        assert_eq!(v("player_world_time_12").as_deref(), Some("12:00 PM"));
        assert_eq!(
            val(&registry(), "player_world_time_24", Some(2)).as_deref(),
            Some("00:00")
        );
    }

    #[test]
    fn missing_and_offline_players() {
        let r = registry();
        for ph in [
            "player_name",
            "player_ping",
            "player_world",
            "player_online",
            "player_x",
        ] {
            assert_eq!(val(&r, ph, None), None, "{ph}");
        }
        // A UUID that is not in the snapshot is an offline player.
        assert_eq!(val(&r, "player_online", Some(99)).as_deref(), Some("no"));
        assert_eq!(val(&r, "player_name", Some(99)), None);
        assert_eq!(val(&r, "player_online", Some(1)).as_deref(), Some("yes"));
    }

    #[test]
    fn unknown_and_malformed_params() {
        for ph in [
            "player",
            "player_",
            "player_nope",
            "player_name_",
            "player__name",
            "player_name ",
            "player_x_",
            "player_ping__",
            "player_ping_",
        ] {
            assert_eq!(val(&registry(), ph, Some(1)), None, "{ph}");
        }
        assert_eq!(v("player_NaMe").as_deref(), Some("Steve"));
    }

    #[test]
    fn unicode_names() {
        let r = registry();
        r.snapshot()
            .update_player(super::super::testing::uuid(1), |p| {
                p.name = "Jürgen".into();
                p.display_name = "§Jürgen".into();
                p.world = Some("Überwelt".into());
            });
        assert_eq!(val(&r, "player_name", Some(1)).as_deref(), Some("Jürgen"));
        assert_eq!(val(&r, "player_ping_jürgen", None).as_deref(), Some("42"));
        assert_eq!(
            val(&r, "player_world", Some(1)).as_deref(),
            Some("Überwelt")
        );
        assert_eq!(val(&r, "player_time", Some(1)).as_deref(), Some("0"));
    }

    #[test]
    fn listing_names_every_placeholder() {
        let list = PlayerExpansion.placeholders();
        assert!(list.contains(&"%player_name%".to_owned()));
        assert_eq!(list.len(), KEYS.len());
    }
}
