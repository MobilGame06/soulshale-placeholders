//! The `game` group: `player`, `server`, `world` and `time`.
//!
//! Every expansion here reads only the [`Snapshot`], never the server, so they answer on any
//! thread. Fixed keywords are case-insensitive; world and player names keep their case (they
//! are matched ignoring case, and a world name is printed as the world spells it).
//!
//! Shared rules:
//!
//! * a placeholder that needs a player answers `None` when no player is given or the player is
//!   not in the snapshot (offline), except `online`, which answers `false` then;
//! * unknown keywords, empty arguments (`%world_players_%`) answer `None`;
//! * booleans go through [`Context::bool_text`](crate::engine::Context::bool_text);
//! * values are plain text; colours are legacy `&` codes and only where documented.

use std::sync::Arc;

use crate::engine::Expansion;
use crate::settings::Settings;
use crate::snapshot::{Snapshot, WorldData};

pub mod player;
pub mod server;
pub mod time;
pub mod versions;
pub mod world;

/// The expansions of this group.
pub fn all(_settings: &Settings, _snapshot: &Snapshot) -> Vec<Arc<dyn Expansion>> {
    vec![
        Arc::new(player::PlayerExpansion),
        Arc::new(server::ServerExpansion),
        Arc::new(world::WorldExpansion),
        Arc::new(time::TimeExpansion),
    ]
}

/// The author shown in `/papi info`.
pub(crate) const AUTHOR: &str = "soulshale";
/// The version shown in `/papi info`.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The longest date pattern (bytes) `%time_...%` and `%server_time_...%` format. The date
/// formatter is linear; the cap only bounds the work and the output of one placeholder.
pub(crate) const MAX_PATTERN_BYTES: usize = 1024;

/// `params` is `key_<arg>` (key compared ignoring case): returns `arg`, which is never empty.
/// `key` alone, `key_` and other keys answer `None`.
pub(crate) fn after_key<'a>(params: &'a str, key: &str) -> Option<&'a str> {
    let head = params.get(..key.len())?;
    if !head.eq_ignore_ascii_case(key) {
        return None;
    }
    let rest = params[key.len()..].strip_prefix('_')?;
    (!rest.is_empty()).then_some(rest)
}

/// A world name as written in a placeholder: `*name*` protects underscores like PlaceholderAPI
/// does (`*world_the_end*`); the stars are optional.
pub(crate) fn world_name_arg(arg: &str) -> &str {
    match arg.strip_prefix('*').and_then(|a| a.strip_suffix('*')) {
        Some(inner) if !inner.is_empty() => inner,
        _ => arg,
    }
}

/// The world an argument names. `$` is the world of `player` (the local world).
pub(crate) fn find_world(
    snapshot: &Snapshot,
    player_world: Option<&str>,
    arg: &str,
) -> Option<WorldData> {
    let name = if arg == "$" {
        player_world?
    } else {
        world_name_arg(arg)
    };
    snapshot.world(name)
}

/// `h:mm` of a world's time of day in ticks (tick 0 is 06:00), 24 hour clock `HH:mm`.
pub(crate) fn clock_24(ticks: i64) -> String {
    let (h, m) = hour_minute(ticks);
    format!("{h:02}:{m:02}")
}

/// 12 hour clock `h:mm AM`.
pub(crate) fn clock_12(ticks: i64) -> String {
    let (h, m) = hour_minute(ticks);
    let suffix = if h < 12 { "AM" } else { "PM" };
    let h12 = match h % 12 {
        0 => 12,
        n => n,
    };
    format!("{h12}:{m:02} {suffix}")
}

fn hour_minute(ticks: i64) -> (i64, i64) {
    let t = ticks.rem_euclid(24_000);
    ((t / 1000 + 6) % 24, (t % 1000) * 60 / 1000)
}

/// Builds the `%id_x%` list for `/papi info`.
pub(crate) fn listing(id: &str, keys: &[&str]) -> Vec<String> {
    keys.iter().map(|k| format!("%{id}_{k}%")).collect()
}

#[cfg(test)]
pub(crate) mod testing {
    //! Helpers for the tests of the four expansions.

    use soulshale_plugin::Uuid;

    use crate::engine::Registry;
    use crate::settings::Settings;
    use crate::snapshot::{PlayerData, ServerData, Snapshot, Weather, WorldData};

    pub fn uuid(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    /// A registry with the game expansions and a small world: player 1 "Steve" in "World",
    /// player 2 "Alex" in the nether.
    pub fn registry() -> Registry {
        let snapshot = Snapshot::new();
        let mut steve = PlayerData::new(uuid(1), "Steve", 1_700_200_000_000);
        steve.ping = 42;
        steve.game_mode = 1;
        steve.op_level = 4;
        steve.world = Some("World".into());
        steve.dimension = Some("minecraft:overworld".into());
        steve.x = 10.7;
        steve.y = 64.0;
        steve.z = -3.2;
        steve.yaw = 90.0;
        steve.pitch = -12.5;
        steve.locale = Some("de_de".into());
        steve.first_played = Some(1_700_000_000_000);
        steve.last_played = Some(1_700_100_000_000);
        snapshot.upsert_player(steve);
        let mut alex = PlayerData::new(uuid(2), "Alex", 2_000_000);
        alex.world = Some("Welt_Nether".into());
        snapshot.upsert_player(alex);
        snapshot.set_server(ServerData {
            online: 2,
            max_players: 20,
            tps: 19.87654,
            mspt: 12.3456,
            tick: 123_456,
            tick_rate: 20.0,
            window_1m: None,
            window_5m: None,
            resources: Default::default(),
            motd: None,
            motd_plain: None,
            protocol: None,
            version: None,
            started_at_ms: 1_000,
            refreshed_at_ms: 2_000,
        });
        snapshot.set_worlds(vec![
            WorldData {
                name: "World".into(),
                dimension: "minecraft:overworld".into(),
                environment: 0,
                loaded: true,
                time: 6000,
                weather: Weather::Rain,
                raining: true,
                thundering: false,
                players: 1,
                handle: (0, 0),
            },
            WorldData {
                name: "Welt_Nether".into(),
                dimension: "minecraft:the_nether".into(),
                environment: 1,
                loaded: true,
                time: 18_000,
                weather: Weather::Clear,
                raining: false,
                thundering: false,
                players: 1,
                handle: (1, 0),
            },
            WorldData {
                name: "Überwelt".into(),
                dimension: "custom".into(),
                environment: 9,
                loaded: false,
                time: 0,
                weather: Weather::Thunder,
                raining: true,
                thundering: true,
                players: 0,
                handle: (2, 0),
            },
        ]);
        let registry = Registry::new(Settings::default(), snapshot);
        for e in super::all(&Settings::default(), registry.snapshot()) {
            registry.register(e, "test").expect("register");
        }
        registry
    }

    /// `%placeholder%` for a player, split like the parser does.
    pub fn val(registry: &Registry, placeholder: &str, player: Option<u128>) -> Option<String> {
        let (id, params) = placeholder.split_once('_').unwrap_or((placeholder, ""));
        registry.value(id, params, player.map(uuid))
    }
}
