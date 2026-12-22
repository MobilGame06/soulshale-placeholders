//! The `world` expansion: time, weather and player counts of the server's worlds.
//!
//! Most placeholders take a world as their last parameter: `%world_players_Lobby%`. Without
//! one they use the world of the player the text is for (`%world_players%`, same as
//! `%world_players_$%`). Wrap names that contain `_` in stars: `%world_time_*world_the_end*%`
//! (a star-less name works too when it is the whole rest of the placeholder).

use crate::engine::{Context, Expansion};
use crate::snapshot::WorldData;

use super::{AUTHOR, VERSION, after_key, clock_12, clock_24, find_world, listing};

/// Ticks of a day.
pub const DAY_TICKS: i64 = 24_000;
/// Time of day (ticks) at which the night begins for `is_day`/`is_night`.
pub const NIGHT_STARTS_TICKS: i64 = 12_000;

const KEYS: &[&str] = &[
    "name",
    "name_<world>",
    "total",
    "list",
    "exists_<world>",
    "loaded_<world>",
    "time",
    "time_<world>",
    "ticks",
    "ticks_<world>",
    "time_24",
    "time_24_<world>",
    "time_12",
    "time_12_<world>",
    "timein12_<world>",
    "players",
    "players_<world>",
    "weather",
    "weather_<world>",
    "raining",
    "raining_<world>",
    "thunder",
    "thunder_<world>",
    "environment",
    "environment_<world>",
    "dimension",
    "dimension_<world>",
    "is_day",
    "is_day_<world>",
    "is_night",
    "is_night_<world>",
];

/// Fields that take an optional world; longer names first so `time_24` beats `time`.
const FIELDS: &[&str] = &[
    "time_24",
    "time_12",
    "timein12",
    "time",
    "ticks",
    "players",
    "weather",
    "thunder",
    "raining",
    "environment",
    "dimension",
    "is_day",
    "is_night",
    "loaded",
    "exists",
    "name",
];

/// `%world_...%`.
pub struct WorldExpansion;

impl Expansion for WorldExpansion {
    fn identifier(&self) -> &str {
        "world"
    }
    fn author(&self) -> &str {
        AUTHOR
    }
    fn version(&self) -> &str {
        VERSION
    }
    fn description(&self) -> &str {
        "Worlds: name, time of day, weather, environment and player counts."
    }
    fn placeholders(&self) -> Vec<String> {
        listing("world", KEYS)
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        let snapshot = cx.snapshot();
        let lower = params.to_ascii_lowercase();
        match lower.as_str() {
            "total" => return Some(snapshot.worlds().len().to_string()),
            "list" => {
                let names: Vec<String> = snapshot.worlds().into_iter().map(|w| w.name).collect();
                return Some(names.join(", "));
            }
            _ => {}
        }
        let (field, arg) = split(params)?;
        let player_world = cx
            .player
            .and_then(|uuid| snapshot.player(uuid))
            .and_then(|p| p.world);
        // The world a field talks about: the argument, else the player's world.
        let lookup = |arg: Option<&str>| -> Option<WorldData> {
            match arg {
                Some(a) => find_world(snapshot, player_world.as_deref(), a),
                None => snapshot.world(player_world.as_deref()?),
            }
        };
        if matches!(field, "exists" | "loaded") {
            let arg = arg?;
            let world = find_world(snapshot, player_world.as_deref(), arg);
            return Some(cx.bool_text(world.is_some_and(|w| field == "exists" || w.loaded)));
        }
        // `name` of the player's own world still answers when the world list lacks it.
        if field == "name" && arg.is_none() {
            return player_world;
        }
        let w = lookup(arg)?;
        let out = match field {
            "name" => w.name,
            "time" | "ticks" => w.time.to_string(),
            "time_24" => clock_24(w.time),
            "time_12" | "timein12" => clock_12(w.time),
            "players" => w.players.to_string(),
            "weather" => w.weather.name().to_owned(),
            "thunder" => cx.bool_text(w.thundering),
            "raining" => cx.bool_text(w.raining),
            "environment" => environment_name(w.environment).to_owned(),
            "dimension" => w.dimension,
            "is_day" => cx.bool_text(is_day(w.time)),
            "is_night" => cx.bool_text(!is_day(w.time)),
            _ => return None,
        };
        Some(out)
    }
}

/// Splits `time_24_Lobby` into (`time_24`, `Some("Lobby")`) and `time` into (`time`, `None`).
/// Trailing underscores and empty arguments do not match.
fn split(params: &str) -> Option<(&'static str, Option<&str>)> {
    FIELDS.iter().find_map(|&field| {
        if params.eq_ignore_ascii_case(field) {
            Some((field, None))
        } else {
            after_key(params, field).map(|arg| (field, Some(arg)))
        }
    })
}

/// Whether a time of day (ticks, any value) is before the night starts.
pub fn is_day(ticks: i64) -> bool {
    ticks.rem_euclid(DAY_TICKS) < NIGHT_STARTS_TICKS
}

/// Lower-case environment of an `abi::worlds::environment` id.
pub fn environment_name(environment: u32) -> &'static str {
    match environment {
        0 => "normal",
        1 => "nether",
        2 => "the_end",
        _ => "custom",
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{registry, uuid, val};
    use super::*;

    fn v(ph: &str) -> Option<String> {
        val(&registry(), ph, None)
    }

    fn vp(ph: &str, p: u128) -> Option<String> {
        val(&registry(), ph, Some(p))
    }

    #[test]
    fn totals_and_names() {
        assert_eq!(v("world_total").as_deref(), Some("3"));
        assert_eq!(
            v("world_list").as_deref(),
            Some("World, Welt_Nether, Überwelt")
        );
        assert_eq!(v("world_name_world").as_deref(), Some("World"));
        assert_eq!(
            v("world_name_*welt_nether*").as_deref(),
            Some("Welt_Nether")
        );
        // Matching ignores ASCII case only.
        assert_eq!(v("world_name_überwelt"), None);
        assert_eq!(v("world_name_missing"), None);
    }

    #[test]
    fn unicode_world_names_keep_their_case() {
        assert_eq!(v("world_name_Überwelt").as_deref(), Some("Überwelt"));
        assert_eq!(v("world_players_Überwelt").as_deref(), Some("0"));
        assert_eq!(v("world_weather_Überwelt").as_deref(), Some("thunder"));
    }

    #[test]
    fn own_world_without_argument() {
        assert_eq!(vp("world_name", 1).as_deref(), Some("World"));
        assert_eq!(vp("world_players", 1).as_deref(), Some("1"));
        assert_eq!(vp("world_players_$", 2).as_deref(), Some("1"));
        assert_eq!(vp("world_time", 2).as_deref(), Some("18000"));
        assert_eq!(vp("world_NAME", 2).as_deref(), Some("Welt_Nether"));
        assert_eq!(v("world_name"), None);
        assert_eq!(v("world_players"), None);
        assert_eq!(v("world_players_$"), None);
        // A player in a world the snapshot does not list still gets the name.
        let r = registry();
        r.snapshot()
            .update_player(uuid(1), |p| p.world = Some("Hidden".into()));
        assert_eq!(val(&r, "world_name", Some(1)).as_deref(), Some("Hidden"));
        assert_eq!(val(&r, "world_players", Some(1)), None);
    }

    #[test]
    fn time_family() {
        assert_eq!(v("world_time_World").as_deref(), Some("6000"));
        assert_eq!(v("world_ticks_World").as_deref(), Some("6000"));
        assert_eq!(v("world_time_24_World").as_deref(), Some("12:00"));
        assert_eq!(v("world_time_12_World").as_deref(), Some("12:00 PM"));
        assert_eq!(
            v("world_timein12_*Welt_Nether*").as_deref(),
            Some("12:00 AM")
        );
        assert_eq!(vp("world_time_24", 1).as_deref(), Some("12:00"));
        assert_eq!(vp("world_time_12", 1).as_deref(), Some("12:00 PM"));
        assert_eq!(vp("world_ticks", 1).as_deref(), Some("6000"));
        assert_eq!(v("world_time_24_Überwelt").as_deref(), Some("06:00"));
        assert_eq!(v("world_time_24"), None);
    }

    #[test]
    fn clock_math() {
        for (ticks, c24, c12) in [
            (0, "06:00", "6:00 AM"),
            (6000, "12:00", "12:00 PM"),
            (18_000, "00:00", "12:00 AM"),
            (1000, "07:00", "7:00 AM"),
            (23_999, "05:59", "5:59 AM"),
            (24_000, "06:00", "6:00 AM"),
            (-1, "05:59", "5:59 AM"),
        ] {
            assert_eq!(clock_24(ticks), c24, "{ticks}");
            assert_eq!(clock_12(ticks), c12, "{ticks}");
        }
        assert_eq!(clock_24(i64::MAX).len(), 5);
        assert_eq!(clock_24(i64::MIN).len(), 5);
        assert!(clock_12(i64::MIN).ends_with('M'));
        assert!(is_day(0) && is_day(11_999) && !is_day(12_000) && !is_day(23_999));
        assert!(is_day(24_000) && !is_day(-1));
    }

    #[test]
    fn weather_and_environment() {
        assert_eq!(v("world_weather_World").as_deref(), Some("rain"));
        assert_eq!(v("world_raining_World").as_deref(), Some("yes"));
        assert_eq!(v("world_thunder_World").as_deref(), Some("no"));
        assert_eq!(v("world_thunder_Überwelt").as_deref(), Some("yes"));
        assert_eq!(vp("world_weather", 2).as_deref(), Some("clear"));
        assert_eq!(v("world_environment_World").as_deref(), Some("normal"));
        assert_eq!(
            v("world_environment_*Welt_Nether*").as_deref(),
            Some("nether")
        );
        assert_eq!(v("world_environment_Überwelt").as_deref(), Some("custom"));
        assert_eq!(
            v("world_dimension_World").as_deref(),
            Some("minecraft:overworld")
        );
        assert_eq!(v("world_is_day_World").as_deref(), Some("yes"));
        assert_eq!(v("world_is_night_*Welt_Nether*").as_deref(), Some("yes"));
        assert_eq!(vp("world_is_night", 1).as_deref(), Some("no"));
        assert_eq!(environment_name(2), "the_end");
    }

    #[test]
    fn exists_and_loaded() {
        assert_eq!(v("world_exists_world").as_deref(), Some("yes"));
        assert_eq!(v("world_exists_nope").as_deref(), Some("no"));
        assert_eq!(v("world_loaded_World").as_deref(), Some("yes"));
        assert_eq!(v("world_loaded_Überwelt").as_deref(), Some("no"));
        assert_eq!(v("world_loaded_nope").as_deref(), Some("no"));
        assert_eq!(v("world_exists"), None);
        assert_eq!(v("world_exists_"), None);
    }

    #[test]
    fn unknown_unfinished_and_uppercase() {
        for ph in [
            "world",
            "world_",
            "world_nope",
            "world_time_",
            "world_players_",
            "world_players_nope",
            "world_time_24_",
            "world__time",
            "world_players__",
            "world_*_",
            "world_name_**",
        ] {
            assert_eq!(vp(ph, 1), None, "{ph}");
        }
        assert_eq!(v("world_PLAYERS_World").as_deref(), Some("1"));
        assert_eq!(v("world_Time_24_World").as_deref(), Some("12:00"));
    }

    #[test]
    fn extreme_values() {
        let r = registry();
        r.snapshot().set_worlds(vec![WorldData {
            name: "Big".into(),
            time: i64::MIN,
            players: usize::MAX,
            ..WorldData::default()
        }]);
        assert_eq!(
            val(&r, "world_time_Big", None).as_deref(),
            Some(i64::MIN.to_string().as_str())
        );
        assert!(val(&r, "world_time_24_Big", None).is_some());
        assert_eq!(
            val(&r, "world_players_Big", None).as_deref(),
            Some(usize::MAX.to_string().as_str())
        );
    }
}
