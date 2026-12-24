//! The `player` expansion: the player the text is for, read from the snapshot.

use super::{AUTHOR, VERSION, after_key, clock_12, clock_24, listing};
use crate::engine::{Context, Expansion, format};
use crate::settings::{PLAY_TIME_STATISTIC, normalize_statistic};

/// Ping up to this value (ms) is green in `colored_ping`.
pub const PING_GOOD_MS: i32 = 75;
/// Ping up to this value (ms) is yellow in `colored_ping`, above it red.
pub const PING_OK_MS: i32 = 150;
/// A first join this close to the current join counts as "new" (`has_played_before` false).
pub const NEW_PLAYER_WINDOW_MS: i64 = 60_000;

const KEYS: &[&str] = &[
    "name",
    "displayname",
    "displayname_plain",
    "listname",
    "listname_plain",
    "handshake_host",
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
    "health",
    "health_rounded",
    "max_health",
    "food_level",
    "saturation",
    "level",
    "exp",
    "total_exp",
    "current_exp",
    "exp_to_level",
    "exp_progress",
    "air",
    "fire_ticks",
    "is_flying",
    "is_sneaking",
    "is_sprinting",
    "held_item_slot",
    "held_item",
    "held_item_amount",
    "statistic_<name>",
    "playtime",
    "playtime_formatted",
];

/// The largest level `exp_to_level` and `current_exp` compute for (a bigger one is a bad read).
const MAX_XP_LEVEL: i64 = 1_000_000;

/// Experience points needed to go from `level` to `level + 1` (Vanilla's formula).
fn xp_for_next_level(level: i64) -> Option<i64> {
    match level {
        0..=15 => Some(2 * level + 7),
        16..=30 => Some(5 * level - 38),
        31..=MAX_XP_LEVEL => Some(9 * level - 158),
        _ => None,
    }
}

/// `(points gathered in the current level, points still missing for the next level)`.
fn xp_in_level(level: i64, progress: f64) -> Option<(i64, i64)> {
    if !progress.is_finite() {
        return None;
    }
    let needed = xp_for_next_level(level)?;
    let have = ((progress.clamp(0.0, 1.0) * needed as f64).round() as i64).clamp(0, needed);
    Some((have, needed - have))
}

/// A health-like value: finite and not negative.
fn non_negative(v: f64) -> Option<f64> {
    (v.is_finite() && v >= 0.0).then_some(v)
}

/// The playtime statistic in ticks, under its canonical name.
fn play_ticks(live: &crate::snapshot::LiveData) -> Option<i64> {
    live.statistics
        .get(PLAY_TIME_STATISTIC)
        .map(|v| i64::from((*v).max(0)))
}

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
        let live = || p.live.as_ref();
        if let Some(name) = after_key(&key, "statistic") {
            let name = normalize_statistic(name)?;
            return live()?.statistics.get(&name).map(i32::to_string);
        }
        let out = match key.as_str() {
            "name" => p.name.clone(),
            "displayname" | "display_name" => p.display_name_formatted.clone(),
            "displayname_plain" | "display_name_plain" => p.display_name.clone(),
            "listname" | "list_name" => p.list_name_formatted.clone(),
            "listname_plain" | "list_name_plain" => p.list_name.clone(),
            "handshake_host" => p.handshake_host.clone().filter(|h| !h.is_empty())?,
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
            "health" => finite(non_negative(live()?.health?)?, decimals)?,
            "health_rounded" => {
                non_negative(live()?.health?).map(|h| (h.round() as i64).to_string())?
            }
            "max_health" => finite(non_negative(live()?.max_health?)?, decimals)?,
            "food_level" => live()?.food.filter(|v| *v >= 0)?.to_string(),
            "saturation" => finite(non_negative(live()?.saturation?)?, decimals)?,
            "level" => live()?.xp_level.filter(|v| *v >= 0)?.to_string(),
            "exp" | "total_exp" => live()?.xp_total.filter(|v| *v >= 0)?.to_string(),
            "current_exp" => {
                let l = live()?;
                xp_in_level(l.xp_level?, l.xp_progress?)?.0.to_string()
            }
            "exp_to_level" => {
                let l = live()?;
                xp_in_level(l.xp_level?, l.xp_progress?)?.1.to_string()
            }
            "exp_progress" => {
                let progress = live()?.xp_progress?;
                finite(
                    progress.is_finite().then(|| progress.clamp(0.0, 1.0))?,
                    decimals,
                )?
            }
            "air" => live()?.air?.to_string(),
            "fire_ticks" => live()?.fire_ticks?.max(0).to_string(),
            "is_flying" => cx.bool_text(live()?.flying?),
            "is_sneaking" => cx.bool_text(live()?.sneaking?),
            "is_sprinting" => cx.bool_text(live()?.sprinting?),
            "held_item_slot" => live()?
                .selected_slot
                .filter(|v| (0..=8).contains(v))?
                .to_string(),
            "held_item" => live()?.held_item.clone()?,
            "held_item_amount" => live()?.held_amount?.to_string(),
            "playtime" => (play_ticks(live()?)? / 20).to_string(),
            "playtime_formatted" => format::duration_ms(play_ticks(live()?)?.saturating_mul(50), 0),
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
        assert_eq!(v("player_displayname_plain").as_deref(), Some("Steve"));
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
    fn display_name_formatted_and_plain() {
        let r = registry();
        r.snapshot()
            .update_player(super::super::testing::uuid(1), |p| {
                p.display_name = "[Admin] Steve".into();
                p.display_name_formatted = "&c[Admin] &fSteve".into();
            });
        for (ph, want) in [
            ("player_displayname", "&c[Admin] &fSteve"),
            ("player_display_name", "&c[Admin] &fSteve"),
            ("player_DisplayName", "&c[Admin] &fSteve"),
            ("player_displayname_plain", "[Admin] Steve"),
            ("player_display_name_plain", "[Admin] Steve"),
        ] {
            assert_eq!(val(&r, ph, Some(1)).as_deref(), Some(want), "{ph}");
        }
        assert_eq!(val(&r, "player_displayname", None), None);
        assert_eq!(val(&r, "player_displayname_plain", Some(99)), None);
        assert_eq!(val(&r, "player_displayname_", Some(1)), None);
        // Another player is not touched.
        assert_eq!(
            val(&r, "player_displayname", Some(2)).as_deref(),
            Some("Alex")
        );
    }

    #[test]
    fn list_name_formatted_and_plain() {
        let r = registry();
        // Without a plugin that sets one, the tab list shows the name.
        for ph in ["player_listname", "player_listname_plain"] {
            assert_eq!(val(&r, ph, Some(1)).as_deref(), Some("Steve"), "{ph}");
        }
        r.snapshot()
            .update_player(super::super::testing::uuid(1), |p| {
                p.list_name = "[VIP] Steve".into();
                p.list_name_formatted = "&6[VIP] &fSteve".into();
            });
        for (ph, want) in [
            ("player_listname", "&6[VIP] &fSteve"),
            ("player_list_name", "&6[VIP] &fSteve"),
            ("player_ListName", "&6[VIP] &fSteve"),
            ("player_listname_plain", "[VIP] Steve"),
            ("player_list_name_plain", "[VIP] Steve"),
            ("player_LISTNAME_PLAIN", "[VIP] Steve"),
        ] {
            assert_eq!(val(&r, ph, Some(1)).as_deref(), Some(want), "{ph}");
        }
        // The chat name is a different value.
        assert_eq!(
            val(&r, "player_displayname", Some(1)).as_deref(),
            Some("Steve")
        );
        // No player, an offline player, a stray suffix: unresolved.
        for (ph, who) in [
            ("player_listname", None),
            ("player_listname_plain", Some(99)),
            ("player_listname_", Some(1)),
            ("player_listname_x", Some(1)),
            ("player_list_", Some(1)),
        ] {
            assert_eq!(val(&r, ph, who), None, "{ph}");
        }
        assert_eq!(val(&r, "player_listname", Some(2)).as_deref(), Some("Alex"));
    }

    #[test]
    fn list_name_keeps_unicode_and_empty_is_not_a_name() {
        let r = registry();
        r.snapshot()
            .update_player(super::super::testing::uuid(1), |p| {
                p.list_name = "Überstève ✔".into();
                p.list_name_formatted = "&aÜberstève ✔".into();
            });
        assert_eq!(
            val(&r, "player_listname_plain", Some(1)).as_deref(),
            Some("Überstève ✔")
        );
        assert_eq!(
            val(&r, "player_listname", Some(1)).as_deref(),
            Some("&aÜberstève ✔")
        );
    }

    #[test]
    fn handshake_host() {
        let r = registry();
        assert_eq!(val(&r, "player_handshake_host", Some(1)), None);
        for host in [
            "mc.example.org",
            "mc.example.org:25565",
            "mc.example.org.?_o=example.org%3A25565:25565",
            "127.0.0.1",
            "[::1]",
        ] {
            r.snapshot()
                .update_player(super::super::testing::uuid(1), |p| {
                    p.handshake_host = Some(host.into());
                });
            assert_eq!(
                val(&r, "player_handshake_host", Some(1)).as_deref(),
                Some(host)
            );
            assert_eq!(
                val(&r, "player_HANDSHAKE_HOST", Some(1)).as_deref(),
                Some(host)
            );
        }
        // Empty is unknown, not an empty answer.
        r.snapshot()
            .update_player(super::super::testing::uuid(1), |p| {
                p.handshake_host = Some(String::new());
            });
        assert_eq!(val(&r, "player_handshake_host", Some(1)), None);
        // Other players, offline players and no player stay unresolved.
        assert_eq!(val(&r, "player_handshake_host", Some(2)), None);
        assert_eq!(val(&r, "player_handshake_host", Some(99)), None);
        assert_eq!(val(&r, "player_handshake_host", None), None);
        assert_eq!(val(&r, "player_handshake_host_", Some(1)), None);
    }

    #[test]
    fn new_player_names_are_listed() {
        let list = PlayerExpansion.placeholders();
        for p in [
            "%player_listname%",
            "%player_listname_plain%",
            "%player_handshake_host%",
        ] {
            assert!(list.iter().any(|x| x == p), "{p}");
        }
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

    fn with_live(live: crate::snapshot::LiveData) -> crate::engine::Registry {
        let r = registry();
        r.snapshot().set_live(super::super::testing::uuid(1), live);
        r
    }

    fn live() -> crate::snapshot::LiveData {
        crate::snapshot::LiveData {
            health: Some(18.5),
            max_health: Some(20.0),
            food: Some(17),
            saturation: Some(4.25),
            xp_level: Some(30),
            xp_progress: Some(0.5),
            xp_total: Some(1395),
            air: Some(300),
            fire_ticks: Some(-1),
            flying: Some(false),
            sneaking: Some(true),
            sprinting: Some(false),
            selected_slot: Some(3),
            held_item: Some("minecraft:diamond_sword".into()),
            held_amount: Some(1),
            statistics: [
                (PLAY_TIME_STATISTIC.to_owned(), 72_000),
                ("minecraft.custom:minecraft.jump".to_owned(), 5),
            ]
            .into(),
            updated_ms: 1,
            ..Default::default()
        }
    }

    #[test]
    fn live_values_are_answered_from_the_cache() {
        let r = with_live(live());
        for (ph, want) in [
            ("player_health", "18.50"),
            ("player_health_rounded", "19"),
            ("player_max_health", "20.00"),
            ("player_food_level", "17"),
            ("player_saturation", "4.25"),
            ("player_level", "30"),
            ("player_exp", "1395"),
            ("player_total_exp", "1395"),
            ("player_current_exp", "56"),
            ("player_exp_to_level", "56"),
            ("player_exp_progress", "0.50"),
            ("player_air", "300"),
            ("player_fire_ticks", "0"),
            ("player_is_flying", "no"),
            ("player_is_sneaking", "yes"),
            ("player_is_sprinting", "no"),
            ("player_held_item_slot", "3"),
            ("player_held_item", "minecraft:diamond_sword"),
            ("player_held_item_amount", "1"),
            ("player_statistic_minecraft:custom:minecraft:jump", "5"),
            ("player_statistic_minecraft.custom:minecraft.jump", "5"),
            ("player_statistic_Minecraft:Custom:Minecraft:Jump", "5"),
            ("player_playtime", "3600"),
            ("player_playtime_formatted", "1h"),
        ] {
            assert_eq!(val(&r, ph, Some(1)).as_deref(), Some(want), "{ph}");
        }
        // Not listed, or no data yet: unresolved.
        assert_eq!(
            val(
                &r,
                "player_statistic_minecraft:custom:minecraft:fly",
                Some(1)
            ),
            None
        );
        assert_eq!(val(&r, "player_statistic_", Some(1)), None);
        assert_eq!(val(&r, "player_statistic", Some(1)), None);
        for ph in [
            "player_health",
            "player_level",
            "player_statistic_x",
            "player_playtime",
            "player_held_item",
        ] {
            assert_eq!(val(&registry(), ph, Some(1)), None, "{ph}");
            assert_eq!(val(&r, ph, Some(99)), None, "{ph}");
        }
    }

    #[test]
    fn an_empty_hand_answers_air_and_zero() {
        let mut l = live();
        l.held_item = Some("minecraft:air".into());
        l.held_amount = Some(0);
        let r = with_live(l.clone());
        assert_eq!(
            val(&r, "player_held_item", Some(1)).as_deref(),
            Some("minecraft:air")
        );
        assert_eq!(
            val(&r, "player_held_item_amount", Some(1)).as_deref(),
            Some("0")
        );
        // A failed read stays unresolved.
        l.held_item = None;
        l.held_amount = None;
        let r = with_live(l);
        assert_eq!(val(&r, "player_held_item", Some(1)), None);
        assert_eq!(val(&r, "player_held_item_amount", Some(1)), None);
    }

    #[test]
    fn bad_live_values_are_unresolved_not_printed() {
        let mut l = live();
        l.health = Some(f64::NAN);
        l.max_health = Some(-1.0);
        l.saturation = Some(f64::INFINITY);
        l.food = Some(-4);
        l.xp_level = Some(-1);
        l.xp_progress = Some(f64::NAN);
        l.xp_total = Some(-7);
        l.selected_slot = Some(40);
        l.air = None;
        let r = with_live(l);
        for ph in [
            "player_health",
            "player_health_rounded",
            "player_max_health",
            "player_saturation",
            "player_food_level",
            "player_level",
            "player_exp",
            "player_current_exp",
            "player_exp_to_level",
            "player_exp_progress",
            "player_held_item_slot",
            "player_air",
        ] {
            assert_eq!(val(&r, ph, Some(1)), None, "{ph}");
        }
        // Huge but valid numbers print; out of range progress is clamped.
        let mut l = live();
        l.food = Some(i64::MAX);
        l.air = Some(i64::MIN);
        l.xp_progress = Some(7.0);
        l.xp_level = Some(i64::MAX);
        l.fire_ticks = Some(i64::MAX);
        let r = with_live(l);
        assert_eq!(
            val(&r, "player_food_level", Some(1)).as_deref(),
            Some("9223372036854775807")
        );
        assert_eq!(
            val(&r, "player_air", Some(1)).as_deref(),
            Some("-9223372036854775808")
        );
        assert_eq!(
            val(&r, "player_exp_progress", Some(1)).as_deref(),
            Some("1.00")
        );
        assert_eq!(val(&r, "player_exp_to_level", Some(1)), None);
        assert_eq!(
            val(&r, "player_fire_ticks", Some(1)).as_deref(),
            Some("9223372036854775807")
        );
    }

    #[test]
    fn experience_math_follows_vanilla() {
        assert_eq!(xp_for_next_level(0), Some(7));
        assert_eq!(xp_for_next_level(15), Some(37));
        assert_eq!(xp_for_next_level(16), Some(42));
        assert_eq!(xp_for_next_level(30), Some(112));
        assert_eq!(xp_for_next_level(31), Some(121));
        assert_eq!(xp_for_next_level(-1), None);
        assert_eq!(
            xp_for_next_level(MAX_XP_LEVEL),
            Some(9 * MAX_XP_LEVEL - 158)
        );
        assert_eq!(xp_for_next_level(MAX_XP_LEVEL + 1), None);
        assert_eq!(xp_for_next_level(1), Some(9));
        assert_eq!(xp_in_level(MAX_XP_LEVEL, 1.0).map(|x| x.1), Some(0));
        assert_eq!(xp_in_level(16, 0.5), Some((21, 21)));
        assert_eq!(xp_in_level(0, f64::INFINITY), None);
        assert_eq!(xp_in_level(0, 0.0), Some((0, 7)));
        assert_eq!(xp_in_level(0, 1.0), Some((7, 0)));
        assert_eq!(xp_in_level(10, -3.0), Some((0, 27)));
        assert_eq!(xp_in_level(10, f64::NAN), None);
    }

    #[test]
    fn playtime_needs_its_statistic_and_never_goes_negative() {
        let mut l = live();
        l.statistics.clear();
        assert_eq!(val(&with_live(l.clone()), "player_playtime", Some(1)), None);
        l.statistics.insert(PLAY_TIME_STATISTIC.into(), -5);
        let r = with_live(l);
        assert_eq!(val(&r, "player_playtime", Some(1)).as_deref(), Some("0"));
        assert_eq!(
            val(&r, "player_playtime_formatted", Some(1)).as_deref(),
            Some("0s")
        );
    }

    #[test]
    fn listing_names_every_placeholder() {
        let list = PlayerExpansion.placeholders();
        assert!(list.contains(&"%player_name%".to_owned()));
        assert_eq!(list.len(), KEYS.len());
    }
}
