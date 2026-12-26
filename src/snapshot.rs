//! A read-only copy of player and server data for placeholders.
//!
//! Placeholder providers run on any thread and may read no world, so they read this snapshot
//! instead of asking the server. [`crate::lifecycle`] refreshes it with a task on the global
//! owner and applies join and quit at once; everything here is plain data and pure.
//!
//! Expansions only read it: [`Snapshot::player`], [`Snapshot::player_by_name`],
//! [`Snapshot::players`], [`Snapshot::server`], [`Snapshot::worlds`], [`Snapshot::world`].
//! Each call returns a copy, so no lock is held while an expansion works.
//!
//! Health, food, XP, air, flying, sneaking, held item and statistics need the player's owner:
//! one repeating task per player on that owner fills [`PlayerData::live`] (see
//! [`crate::lifecycle`]). Until its first run a player has no live data. What the SDK cannot
//! give at all is left out on purpose and is not faked: the client address and brand (the SDK
//! offers no safe accessor to its text). The display name, the MOTD and the version are read by
//! the refresh (see [`ServerData`]).

use std::collections::HashMap;
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

use soulshale_plugin::Uuid;

/// Values only the player's owner can read, copied by the per-player task. Older than one
/// `snapshot.player_refresh_ticks` period at most; a read that failed keeps the previous value.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveData {
    pub health: Option<f64>,
    pub max_health: Option<f64>,
    pub food: Option<i64>,
    pub saturation: Option<f64>,
    pub xp_level: Option<i64>,
    /// Progress to the next level, 0 to 1.
    pub xp_progress: Option<f64>,
    pub xp_total: Option<i64>,
    pub air: Option<i64>,
    pub fire_ticks: Option<i64>,
    pub flying: Option<bool>,
    pub sneaking: Option<bool>,
    pub sprinting: Option<bool>,
    /// Selected hotbar slot, 0 to 8.
    pub selected_slot: Option<i64>,
    /// Item id of the main hand (`minecraft:air` when empty).
    pub held_item: Option<String>,
    pub held_amount: Option<u32>,
    /// The configured statistics, by lower-case name.
    pub statistics: HashMap<String, i32>,
    /// When the task last ran, in milliseconds since the epoch.
    pub updated_ms: i64,
    /// Bit set of the fields above that are the previous value because the last read failed
    /// (see `lifecycle::merge_live`); such a value is kept for one period only.
    pub carried: u32,
    /// The statistics that are the previous value, by the same rule.
    pub carried_statistics: Vec<String>,
}

/// What the snapshot knows about one online player.
#[derive(Clone, Debug)]
pub struct PlayerData {
    pub uuid: Uuid,
    pub name: String,
    /// The chat name as plain words (`Player::display_name`, flattened; the name itself until a
    /// plugin sets another one, and when the read failed).
    pub display_name: String,
    /// The chat name with `&` codes for its colours and decorations.
    pub display_name_formatted: String,
    /// The name of the tab list as plain words (`Player::list_name`, flattened; the name itself
    /// until a plugin sets another one, and when the read failed).
    pub list_name: String,
    /// The tab list name with `&` codes.
    pub list_name_formatted: String,
    /// The host the client typed, as its handshake carried it (`LoginEvent::handshake_host`);
    /// `None` when the login event was not seen or the client sent none.
    pub handshake_host: Option<String>,
    /// Latency in milliseconds.
    pub ping: i32,
    /// One of `abi::game_mode` (0 survival, 1 creative, 2 adventure, 3 spectator).
    pub game_mode: u32,
    /// Operator level, 0 for none.
    pub op_level: u32,
    /// Name of the world the player is in, when known.
    pub world: Option<String>,
    /// Dimension key of that world (`minecraft:overworld`), when known.
    pub dimension: Option<String>,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
    pub alive: bool,
    pub spectator: bool,
    /// The client language such as `en_us`, known after the client reported it.
    pub locale: Option<String>,
    /// When the player joined, in milliseconds since the epoch (the plugin's own clock).
    pub joined_at_ms: i64,
    /// First join of the player ever, in milliseconds since the epoch.
    pub first_played: Option<i64>,
    /// Last time the player's data was saved before this session, in milliseconds.
    pub last_played: Option<i64>,
    /// Health, food, XP and the like; `None` until the player's task ran once.
    pub live: Option<LiveData>,
}

impl PlayerData {
    /// A new entry with only the identity known.
    pub fn new(uuid: Uuid, name: &str, joined_at_ms: i64) -> Self {
        Self {
            uuid,
            name: name.to_owned(),
            display_name: name.to_owned(),
            display_name_formatted: name.to_owned(),
            list_name: name.to_owned(),
            list_name_formatted: name.to_owned(),
            handshake_host: None,
            ping: 0,
            game_mode: 0,
            op_level: 0,
            world: None,
            dimension: None,
            x: 0.0,
            y: 0.0,
            z: 0.0,
            yaw: 0.0,
            pitch: 0.0,
            alive: true,
            spectator: false,
            locale: None,
            joined_at_ms,
            first_played: None,
            last_played: None,
            live: None,
        }
    }

    /// The key of the player in maps.
    pub fn id(&self) -> u128 {
        self.uuid.to_u128()
    }

    /// Whether the player is an operator.
    pub fn is_op(&self) -> bool {
        self.op_level > 0
    }

    /// The name of the game mode in lower case.
    pub fn game_mode_name(&self) -> &'static str {
        game_mode_name(self.game_mode)
    }
}

/// The name of a game mode id.
pub fn game_mode_name(id: u32) -> &'static str {
    match id {
        0 => "survival",
        1 => "creative",
        2 => "adventure",
        3 => "spectator",
        _ => "unknown",
    }
}

/// How long the host of a login that has not joined is kept (milliseconds).
const HANDSHAKE_KEEP_MS: i64 = 600_000;
/// The most logins kept that have not joined (a flood of refused logins cannot grow it).
const HANDSHAKE_PENDING_MAX: usize = 1024;

/// The longest host kept (characters); the protocol allows 255.
const HANDSHAKE_HOST_MAX_CHARS: usize = 255;

/// The host as a client sent it, made safe to print: the client chooses these bytes, so control
/// characters, `\u{a7}` and `&` (which a text with colour codes would act on) are dropped and the
/// length is bounded.
fn clean_host(host: &str) -> String {
    host.chars()
        .filter(|c| !c.is_control() && *c != '\u{a7}' && *c != '&')
        .take(HANDSHAKE_HOST_MAX_CHARS)
        .collect()
}

/// The weather of the server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weather {
    #[default]
    Clear,
    Rain,
    Thunder,
}

impl Weather {
    /// From an `abi::worlds::weather` id.
    pub fn from_id(id: u32) -> Self {
        match id {
            1 => Self::Rain,
            2 => Self::Thunder,
            _ => Self::Clear,
        }
    }

    /// Lower-case name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Rain => "rain",
            Self::Thunder => "thunder",
        }
    }
}

/// What the snapshot knows about one world.
#[derive(Clone, Debug, Default)]
pub struct WorldData {
    /// The world's name (folder), or a stand-in when it could not be found out.
    pub name: String,
    /// `minecraft:overworld`, `minecraft:the_nether`, `minecraft:the_end`, or `custom`.
    pub dimension: String,
    /// One of `abi::worlds::environment`.
    pub environment: u32,
    pub loaded: bool,
    /// Time of day in ticks.
    pub time: i64,
    pub weather: Weather,
    pub raining: bool,
    pub thundering: bool,
    /// Players in this world.
    pub players: usize,
    /// The world's handle (index, generation), for the refresher.
    pub handle: (u32, u32),
}

/// The dimension key of an `abi::worlds::environment` id.
pub fn dimension_of_environment(environment: u32) -> &'static str {
    match environment {
        0 => "minecraft:overworld",
        1 => "minecraft:the_nether",
        2 => "minecraft:the_end",
        _ => "custom",
    }
}

/// The game version and software of the server.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct VersionData {
    /// The Minecraft version, e.g. `26.4.1`.
    pub game: String,
    /// The Java protocol number of `game`.
    pub protocol: i32,
    /// The server software, e.g. `Soulshale`.
    pub software: String,
    /// The version of the software, e.g. `0.1.0-beta.38`.
    pub software_version: String,
}

/// The longest window the server reports (`server::tick_window`): five minutes of ticks.
pub const TICK_WINDOW_MAX: u32 = 6000;
/// Ticks in the one-minute window (60 s at 20 ticks per second).
pub const TICK_WINDOW_1M: u32 = 1200;
/// Ticks in the five-minute window.
pub const TICK_WINDOW_5M: u32 = TICK_WINDOW_MAX;

/// The figures of the last N ticks (`server::tick_window`), read at a refresh.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TickWindow {
    /// Ticks per second over the window.
    pub tps: f64,
    /// Mean, median, 95th percentile, shortest and longest tick in milliseconds.
    pub mean: f64,
    pub median: f64,
    pub p95: f64,
    pub min: f64,
    pub max: f64,
}

/// The memory and CPU use of the server process (`server::resources()`), read at a refresh.
/// Every field is `None` when the platform does not report it or there is no reading yet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResourceData {
    /// Resident memory in bytes.
    pub memory_used: Option<u64>,
    /// The memory limit of the container, service or job in bytes; `None` without a limit.
    pub memory_limit: Option<u64>,
    /// Cores in use, on average over the last few seconds.
    pub cpu_used: Option<f64>,
    /// The cores the server may use (its quota, may be a fraction, else the machine's CPUs).
    pub cpu_cores: Option<f64>,
}

/// What the snapshot knows about the server.
#[derive(Clone, Debug, Default)]
pub struct ServerData {
    pub online: u32,
    pub max_players: u32,
    pub tps: f64,
    pub mspt: f64,
    /// The server's tick count.
    pub tick: u64,
    pub tick_rate: f64,
    /// The last minute of ticks; `None` until that many ticks ran or when the read failed.
    pub window_1m: Option<TickWindow>,
    /// The last five minutes of ticks, by the same rule.
    pub window_5m: Option<TickWindow>,
    /// Memory and CPU use of the server process.
    pub resources: ResourceData,
    /// The server list text with `&` codes (`server::motd()`, flattened); `None` until read.
    pub motd: Option<String>,
    /// The same without codes.
    pub motd_plain: Option<String>,
    /// The server's protocol number, read once; `None` until it could be read.
    pub protocol: Option<i32>,
    /// The game version and the software (`server::version()`), read once; `None` until read.
    pub version: Option<VersionData>,
    /// When the plugin started, in milliseconds since the epoch (an approximation of the
    /// server's uptime: the SDK has no uptime call).
    pub started_at_ms: i64,
    /// When the snapshot was last refreshed, in milliseconds since the epoch; 0 before the
    /// first refresh.
    pub refreshed_at_ms: i64,
}

#[derive(Default)]
struct Data {
    players: HashMap<u128, PlayerData>,
    /// When players left (milliseconds), so a refresh that was reading while they quit does
    /// not bring them back.
    departed: HashMap<u128, i64>,
    /// Handshake hosts of players that logged in and have not joined yet (the login event comes
    /// first), with the time of the login; dropped at join, quit or when old.
    handshakes: HashMap<u128, (String, i64)>,
    server: ServerData,
    worlds: Vec<WorldData>,
}

/// The shared snapshot. Cloning shares the same data.
#[derive(Clone, Default)]
pub struct Snapshot(Arc<RwLock<Data>>);

impl std::fmt::Debug for Snapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Snapshot")
            .field("players", &self.read().players.len())
            .finish()
    }
}

impl Snapshot {
    /// An empty snapshot.
    pub fn new() -> Self {
        Self::default()
    }

    fn read(&self) -> RwLockReadGuard<'_, Data> {
        self.0.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> RwLockWriteGuard<'_, Data> {
        self.0.write().unwrap_or_else(|e| e.into_inner())
    }

    // Reading.

    /// An online player by UUID.
    pub fn player(&self, uuid: Uuid) -> Option<PlayerData> {
        self.read().players.get(&uuid.to_u128()).cloned()
    }

    /// An online player by name, ignoring case.
    pub fn player_by_name(&self, name: &str) -> Option<PlayerData> {
        self.read()
            .players
            .values()
            .filter(|p| p.name.eq_ignore_ascii_case(name))
            // An exact match first, then the lowest UUID: the answer never depends on the
            // order of the map.
            .min_by_key(|p| (p.name != name, p.id()))
            .cloned()
    }

    /// Every online player, sorted by name (ignoring case).
    pub fn players(&self) -> Vec<PlayerData> {
        let mut list: Vec<PlayerData> = self.read().players.values().cloned().collect();
        list.sort_by_key(|p| (p.name.to_ascii_lowercase(), p.name.clone(), p.id()));
        list
    }

    /// How many players the snapshot holds.
    pub fn player_count(&self) -> usize {
        self.read().players.len()
    }

    /// The server's numbers.
    pub fn server(&self) -> ServerData {
        self.read().server.clone()
    }

    /// Every world, in the order the server lists them.
    pub fn worlds(&self) -> Vec<WorldData> {
        self.read().worlds.clone()
    }

    /// A world by name, ignoring case.
    pub fn world(&self, name: &str) -> Option<WorldData> {
        self.read()
            .worlds
            .iter()
            .find(|w| w.name.eq_ignore_ascii_case(name))
            .cloned()
    }

    // Writing (the refresher and the event handlers).

    /// Adds or replaces a player.
    pub fn upsert_player(&self, mut player: PlayerData) {
        let mut data = self.write();
        data.departed.remove(&player.id());
        if player.handshake_host.is_none()
            && let Some((host, _)) = data.handshakes.remove(&player.id())
        {
            player.handshake_host = Some(host);
        }
        data.players.insert(player.id(), player);
    }

    /// Remembers the host a player's client typed (the login event). An empty host clears it.
    /// Kept for an online player at once and for one that has not joined yet until it does;
    /// entries of logins that never joined are dropped after ten minutes.
    pub fn note_handshake_host(&self, uuid: Uuid, host: &str, now_ms: i64) {
        let mut data = self.write();
        let id = uuid.to_u128();
        let host = Some(clean_host(host)).filter(|h| !h.is_empty());
        if let Some(player) = data.players.get_mut(&id) {
            player.handshake_host = host;
            return;
        }
        data.handshakes
            .retain(|_, (_, at)| now_ms.saturating_sub(*at) < HANDSHAKE_KEEP_MS);
        match host {
            Some(host) => {
                // At the limit the oldest login makes room: a flood of logins that never join
                // must not keep a real player's host out.
                if data.handshakes.len() >= HANDSHAKE_PENDING_MAX
                    && !data.handshakes.contains_key(&id)
                    && let Some(oldest) = data
                        .handshakes
                        .iter()
                        .min_by_key(|(_, (_, at))| *at)
                        .map(|(k, _)| *k)
                {
                    data.handshakes.remove(&oldest);
                }
                data.handshakes.insert(id, (host, now_ms));
            }
            None => {
                data.handshakes.remove(&id);
            }
        }
    }

    /// How many logins wait for their join (tests and diagnostics).
    pub fn pending_handshakes(&self) -> usize {
        self.read().handshakes.len()
    }

    /// Changes a player in place; false when it is not in the snapshot.
    pub fn update_player(&self, uuid: Uuid, change: impl FnOnce(&mut PlayerData)) -> bool {
        match self.write().players.get_mut(&uuid.to_u128()) {
            Some(player) => {
                change(player);
                true
            }
            None => false,
        }
    }

    /// Removes a player; false when it was not there.
    pub fn remove_player(&self, uuid: Uuid) -> bool {
        self.remove_player_at(uuid, crate::engine::expansion::now_ms())
    }

    fn remove_player_at(&self, uuid: Uuid, now_ms: i64) -> bool {
        let mut data = self.write();
        let id = uuid.to_u128();
        data.departed.insert(id, now_ms);
        data.handshakes.remove(&id);
        // Old marks only matter to a refresh that started before them; one hour is far more
        // than a refresh takes.
        if data.departed.len() > 64 {
            data.departed
                .retain(|_, at| now_ms.saturating_sub(*at) < 3_600_000);
        }
        data.players.remove(&id).is_some()
    }

    /// Applies a refresh: players in `live` replace the stored ones; stored players that are
    /// not in `live` are dropped unless they joined at or after `keep_joined_since_ms` (they
    /// joined while the refresh was reading and are not in its list yet). Players who left at
    /// or after that moment are not brought back, and what events stored while the refresh
    /// was reading (language, play times, name) is kept.
    pub fn apply_players(&self, live: Vec<PlayerData>, keep_joined_since_ms: i64) {
        let mut data = self.write();
        let mut next: HashMap<u128, PlayerData> = HashMap::new();
        for mut fresh in live {
            let id = fresh.id();
            if data
                .departed
                .get(&id)
                .is_some_and(|&at| at >= keep_joined_since_ms)
            {
                continue;
            }
            if let Some(old) = data.players.get(&id) {
                fresh.locale = old.locale.clone().or(fresh.locale);
                fresh.first_played = old.first_played.or(fresh.first_played);
                fresh.last_played = old.last_played.or(fresh.last_played);
                fresh.joined_at_ms = old.joined_at_ms;
                fresh.handshake_host = old.handshake_host.clone().or(fresh.handshake_host);
                // Written by the player's own task, never by a refresh.
                fresh.live.clone_from(&old.live);
                if fresh.name.is_empty() {
                    fresh.name.clone_from(&old.name);
                    fresh.display_name.clone_from(&old.display_name);
                    fresh
                        .display_name_formatted
                        .clone_from(&old.display_name_formatted);
                    fresh.list_name.clone_from(&old.list_name);
                    fresh
                        .list_name_formatted
                        .clone_from(&old.list_name_formatted);
                }
            } else if fresh.handshake_host.is_none()
                && let Some((host, _)) = data.handshakes.remove(&id)
            {
                fresh.handshake_host = Some(host);
            }
            next.insert(id, fresh);
        }
        for (id, old) in data.players.drain() {
            if old.joined_at_ms >= keep_joined_since_ms {
                next.entry(id).or_insert(old);
            }
        }
        data.players = next;
        data.departed
            .retain(|_, at| *at >= keep_joined_since_ms.saturating_sub(3_600_000));
    }

    /// Replaces the server numbers.
    pub fn set_server(&self, server: ServerData) {
        self.write().server = server;
    }

    /// Replaces the world list.
    pub fn set_worlds(&self, worlds: Vec<WorldData>) {
        self.write().worlds = worlds;
    }

    /// Stores the live values of a player; false when it is not in the snapshot.
    pub fn set_live(&self, uuid: Uuid, live: LiveData) -> bool {
        self.update_player(uuid, |p| p.live = Some(live))
    }

    /// Sets the client language of a player (an event feeds it).
    pub fn set_locale(&self, uuid: Uuid, locale: &str) -> bool {
        self.update_player(uuid, |p| p.locale = Some(locale.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn uuid(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    fn player(n: u128, name: &str, joined: i64) -> PlayerData {
        PlayerData::new(uuid(n), name, joined)
    }

    #[test]
    fn empty_snapshot() {
        let s = Snapshot::new();
        assert!(s.players().is_empty());
        assert!(s.player(uuid(1)).is_none());
        assert!(s.player_by_name("x").is_none());
        assert_eq!(s.server().online, 0);
        assert!(s.worlds().is_empty());
    }

    #[test]
    fn upsert_get_remove() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "Steve", 0));
        assert_eq!(s.player(uuid(1)).map(|p| p.name), Some("Steve".into()));
        assert_eq!(s.player_count(), 1);
        assert!(s.remove_player(uuid(1)));
        assert!(!s.remove_player(uuid(1)));
        assert!(s.player(uuid(1)).is_none());
    }

    #[test]
    fn find_by_name_ignores_case() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "Steve", 0));
        assert!(s.player_by_name("sTEVE").is_some());
        assert!(s.player_by_name("Alex").is_none());
    }

    #[test]
    fn players_are_sorted_by_name() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "bob", 0));
        s.upsert_player(player(2, "Alice", 0));
        s.upsert_player(player(3, "carl", 0));
        let names: Vec<_> = s.players().into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["Alice", "bob", "carl"]);
    }

    #[test]
    fn update_and_locale() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "Steve", 0));
        assert!(s.update_player(uuid(1), |p| p.ping = 42));
        assert!(!s.update_player(uuid(2), |p| p.ping = 1));
        assert!(s.set_locale(uuid(1), "de_de"));
        let p = s.player(uuid(1)).expect("player");
        assert_eq!((p.ping, p.locale.as_deref()), (42, Some("de_de")));
    }

    #[test]
    fn apply_drops_players_that_left() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "a", 10));
        s.upsert_player(player(2, "b", 10));
        s.apply_players(vec![player(1, "a", 10)], 100);
        assert!(s.player(uuid(2)).is_none());
        assert!(s.player(uuid(1)).is_some());
    }

    #[test]
    fn apply_keeps_players_that_joined_during_the_refresh() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "old", 10));
        s.upsert_player(player(2, "new", 150));
        s.apply_players(vec![], 100);
        assert!(s.player(uuid(1)).is_none());
        assert!(s.player(uuid(2)).is_some());
    }

    #[test]
    fn apply_replaces_data_of_live_players() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "a", 10));
        let mut fresh = player(1, "a", 10);
        fresh.ping = 7;
        s.apply_players(vec![fresh], 0);
        assert_eq!(s.player(uuid(1)).map(|p| p.ping), Some(7));
    }

    #[test]
    fn server_and_worlds_round_trip() {
        let s = Snapshot::new();
        s.set_server(ServerData {
            online: 3,
            max_players: 20,
            tps: 19.9,
            ..ServerData::default()
        });
        s.set_worlds(vec![WorldData {
            name: "World".into(),
            players: 2,
            ..WorldData::default()
        }]);
        assert_eq!(s.server().online, 3);
        assert_eq!(s.world("world").map(|w| w.players), Some(2));
        assert!(s.world("nether").is_none());
    }

    #[test]
    fn live_data_survives_a_refresh_and_a_missing_player_is_refused() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "a", 10));
        let live = LiveData {
            health: Some(7.5),
            updated_ms: 5,
            ..LiveData::default()
        };
        assert!(s.set_live(uuid(1), live.clone()));
        assert!(!s.set_live(uuid(2), live.clone()));
        s.apply_players(vec![player(1, "a", 10)], 0);
        assert_eq!(s.player(uuid(1)).and_then(|p| p.live), Some(live));
        assert!(s.player(uuid(2)).is_none());
    }

    #[test]
    fn a_login_host_waits_for_the_join() {
        let s = Snapshot::new();
        s.note_handshake_host(uuid(1), "mc.example.org", 1000);
        assert_eq!(s.pending_handshakes(), 1);
        s.upsert_player(player(1, "a", 1500));
        assert_eq!(s.pending_handshakes(), 0);
        assert_eq!(
            s.player(uuid(1)).and_then(|p| p.handshake_host).as_deref(),
            Some("mc.example.org")
        );
        // A later login of an online player changes the host at once.
        s.note_handshake_host(uuid(1), "other.example.org", 2000);
        assert_eq!(
            s.player(uuid(1)).and_then(|p| p.handshake_host).as_deref(),
            Some("other.example.org")
        );
        assert_eq!(s.pending_handshakes(), 0);
        // An empty host is no host.
        s.note_handshake_host(uuid(1), "", 2500);
        assert_eq!(s.player(uuid(1)).and_then(|p| p.handshake_host), None);
    }

    #[test]
    fn a_refresh_keeps_the_login_host() {
        let s = Snapshot::new();
        s.note_handshake_host(uuid(1), "a.example.org", 10);
        s.upsert_player(player(1, "a", 20));
        // The refresh built its copy from the snapshot before or after: either way it stays.
        s.apply_players(vec![player(1, "a", 20)], 0);
        assert_eq!(
            s.player(uuid(1)).and_then(|p| p.handshake_host).as_deref(),
            Some("a.example.org")
        );
        // A player only the refresh knows still gets the pending host.
        s.note_handshake_host(uuid(2), "b.example.org", 10);
        s.apply_players(vec![player(1, "a", 20), player(2, "b", 20)], 0);
        assert_eq!(
            s.player(uuid(2)).and_then(|p| p.handshake_host).as_deref(),
            Some("b.example.org")
        );
        assert_eq!(s.pending_handshakes(), 0);
    }

    #[test]
    fn the_login_host_is_forgotten_at_quit_and_when_old() {
        let s = Snapshot::new();
        s.note_handshake_host(uuid(1), "a", 0);
        s.remove_player_at(uuid(1), 5);
        assert_eq!(s.pending_handshakes(), 0);
        s.upsert_player(player(1, "a", 6));
        assert_eq!(s.player(uuid(1)).and_then(|p| p.handshake_host), None);
        // A login that never joined goes after ten minutes, with the next login.
        s.note_handshake_host(uuid(2), "x", 0);
        s.note_handshake_host(uuid(3), "y", 599_999);
        assert_eq!(s.pending_handshakes(), 2);
        s.note_handshake_host(uuid(4), "z", 600_001);
        assert_eq!(s.pending_handshakes(), 2);
        // A flood of logins that never join cannot grow the map without bound.
        for n in 0..5000u128 {
            s.note_handshake_host(uuid(100 + n), "h", 700_000);
        }
        assert!(s.pending_handshakes() <= 1024);
        // An empty host clears a pending one.
        s.note_handshake_host(uuid(2), "x", 700_000);
        s.note_handshake_host(uuid(2), "", 700_000);
        s.upsert_player(player(2, "b", 700_001));
        assert_eq!(s.player(uuid(2)).and_then(|p| p.handshake_host), None);
    }

    #[test]
    fn a_full_pending_list_drops_the_oldest_and_keeps_new_logins() {
        let s = Snapshot::new();
        for n in 0..1024u128 {
            s.note_handshake_host(uuid(1000 + n), "flood", 10 + n as i64);
        }
        assert_eq!(s.pending_handshakes(), 1024);
        // A real login still gets in; the oldest entry goes.
        s.note_handshake_host(uuid(1), "real.example.org", 2000);
        assert_eq!(s.pending_handshakes(), 1024);
        s.upsert_player(player(1, "a", 2001));
        assert_eq!(
            s.player(uuid(1)).and_then(|p| p.handshake_host).as_deref(),
            Some("real.example.org")
        );
        s.upsert_player(player(1000, "b", 2002));
        assert_eq!(s.player(uuid(1000)).and_then(|p| p.handshake_host), None);
        // The same player logging in again at the limit replaces its entry and evicts nobody.
        let before = s.pending_handshakes();
        s.note_handshake_host(uuid(1001), "again", 2003);
        assert_eq!(s.pending_handshakes(), before);
    }

    #[test]
    fn a_handshake_host_is_cleaned() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "a", 0));
        let cases = [
            ("mc.example.org\0FML\0", "mc.example.orgFML"),
            ("a\nb\tc\u{1b}[31m", "abc[31m"),
            ("&4Red&lBold \u{a7}a", "4RedlBold a"),
            ("[::1]:25565", "[::1]:25565"),
            (
                "mc.example.org.?_o=example.org%3A25565:25565",
                "mc.example.org.?_o=example.org%3A25565:25565",
            ),
            ("\u{e9}x.example", "\u{e9}x.example"),
        ];
        for (raw, want) in cases {
            s.note_handshake_host(uuid(1), raw, 0);
            assert_eq!(
                s.player(uuid(1)).and_then(|p| p.handshake_host).as_deref(),
                Some(want),
                "{raw:?}"
            );
        }
        // Only noise: no host.
        s.note_handshake_host(uuid(1), "\n&\u{a7}", 0);
        assert_eq!(s.player(uuid(1)).and_then(|p| p.handshake_host), None);
        // A huge host is bounded.
        s.note_handshake_host(uuid(1), &"h".repeat(100_000), 0);
        let host = s.player(uuid(1)).and_then(|p| p.handshake_host).unwrap();
        assert_eq!(host.chars().count(), 255);
    }

    #[test]
    fn a_new_entry_has_the_name_as_list_name() {
        let p = player(1, "Steve", 0);
        assert_eq!(
            (p.list_name.as_str(), p.list_name_formatted.as_str()),
            ("Steve", "Steve")
        );
        assert_eq!(p.handshake_host, None);
        // A refresh that read no name keeps the old tab name.
        let s = Snapshot::new();
        let mut old = player(1, "Steve", 0);
        old.list_name = "[V] Steve".into();
        old.list_name_formatted = "&6[V] Steve".into();
        s.upsert_player(old);
        s.apply_players(vec![player(1, "", 0)], 0);
        let p = s.player(uuid(1)).expect("player");
        assert_eq!(p.list_name, "[V] Steve");
        assert_eq!(p.list_name_formatted, "&6[V] Steve");
    }

    #[test]
    fn clones_share_data() {
        let a = Snapshot::new();
        let b = a.clone();
        a.upsert_player(player(1, "x", 0));
        assert_eq!(b.player_count(), 1);
    }

    #[test]
    fn names_of_modes_weather_and_dimensions() {
        assert_eq!(game_mode_name(1), "creative");
        assert_eq!(game_mode_name(9), "unknown");
        assert_eq!(Weather::from_id(2).name(), "thunder");
        assert_eq!(Weather::from_id(9), Weather::Clear);
        assert_eq!(dimension_of_environment(1), "minecraft:the_nether");
        assert_eq!(dimension_of_environment(3), "custom");
        let mut p = player(1, "x", 0);
        assert!(!p.is_op());
        p.op_level = 4;
        assert!(p.is_op());
        assert_eq!(p.game_mode_name(), "survival");
    }

    #[test]
    fn a_refresh_does_not_bring_back_a_player_who_quit_while_it_read() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "a", 10));
        let live = vec![player(1, "a", 10)];
        s.remove_player_at(uuid(1), 120);
        s.apply_players(live, 100);
        assert!(s.player(uuid(1)).is_none());
        // A rejoin clears the mark; a refresh that started later sees the player.
        s.upsert_player(player(1, "a", 130));
        s.apply_players(vec![player(1, "a", 130)], 125);
        assert!(s.player(uuid(1)).is_some());
        // A quit before the refresh started does not matter to it.
        s.remove_player_at(uuid(1), 50);
        s.apply_players(vec![player(1, "a", 10)], 100);
        assert!(s.player(uuid(1)).is_some());
    }

    #[test]
    fn a_refresh_keeps_what_events_stored_meanwhile() {
        let s = Snapshot::new();
        s.upsert_player(player(1, "a", 10));
        let mut live = player(1, "a", 10);
        live.ping = 9;
        s.set_locale(uuid(1), "de_de");
        s.update_player(uuid(1), |p| p.first_played = Some(5));
        s.apply_players(vec![live], 0);
        let p = s.player(uuid(1)).expect("player");
        assert_eq!(p.ping, 9);
        assert_eq!(p.locale.as_deref(), Some("de_de"));
        assert_eq!(p.first_played, Some(5));
    }

    #[test]
    fn names_that_differ_by_case_resolve_the_same_way_every_time() {
        let s = Snapshot::new();
        for n in 0..20u128 {
            s.upsert_player(player(n + 1, if n % 2 == 0 { "Bob" } else { "bob" }, 0));
        }
        for _ in 0..20 {
            assert_eq!(s.player_by_name("bob").map(|p| p.id()), Some(2));
            assert_eq!(s.player_by_name("BOB").map(|p| p.id()), Some(1));
            assert_eq!(s.player_by_name("Bob").map(|p| p.id()), Some(1));
        }
        let ids: Vec<_> = s.players().iter().map(|p| p.id()).collect();
        assert_eq!(ids, s.players().iter().map(|p| p.id()).collect::<Vec<_>>());
        assert_eq!(ids[0], 1);
    }
}
