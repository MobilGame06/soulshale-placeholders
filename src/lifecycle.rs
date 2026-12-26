//! Joining, leaving, the refresh of the snapshot and reload.
//!
//! The refresh reads only what the SDK documents as readable from any thread (ABI owner
//! `[global]`): server statistics, worlds, player info and positions. It runs as a task on the
//! global owner; join, quit and locale events keep the snapshot exact in between.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, OnceLock};

use soulshale_plugin::abi::worlds::world_flag;
use soulshale_plugin::scheduler::{self, TaskId};
use soulshale_plugin::{
    Ctx, OfflinePlayer, Owner, Player, Result, Uuid, World, WorldHandle, event, server,
};

use crate::component;
use crate::engine::Registry;
use crate::engine::expansion::now_ms;
use crate::settings::normalize_statistic;
use crate::snapshot::{
    LiveData, PlayerData, ResourceData, ServerData, Snapshot, TICK_WINDOW_1M, TICK_WINDOW_5M,
    TickWindow, VersionData, Weather, WorldData, dimension_of_environment,
};
use crate::state::{Placeholders, lock};

/// Reads the server into the snapshot.
pub struct Refresher {
    snapshot: Snapshot,
    registry: Registry,
    /// World names by handle (index, generation).
    names: Mutex<HashMap<(u32, u32), String>>,
    /// The default world's name (`level-name`).
    level: OnceLock<String>,
    /// The server's protocol number, read once and cached (never read inside a placeholder).
    protocol: OnceLock<i32>,
    /// The game version and software, read once (they stay the same while the server runs).
    version: OnceLock<VersionData>,
    started_ms: i64,
    /// The per-player tasks that read health, food, XP and statistics on the player's owner:
    /// the task and when it was started (milliseconds).
    player_tasks: Mutex<TaskBook<TaskId>>,
}

/// The tasks by player: one handle and its start time per player. Generic so that its
/// bookkeeping is tested without a server.
#[derive(Debug)]
pub struct TaskBook<T>(HashMap<u128, (T, i64)>);

impl<T> Default for TaskBook<T> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<T> TaskBook<T> {
    /// Remembers a task; returns the one it replaces (the caller cancels it).
    pub fn replace(&mut self, player: u128, task: T, started_ms: i64) -> Option<T> {
        self.0.insert(player, (task, started_ms)).map(|(t, _)| t)
    }
    pub fn take(&mut self, player: u128) -> Option<T> {
        self.0.remove(&player).map(|(t, _)| t)
    }
    pub fn started(&self, player: u128) -> Option<i64> {
        self.0.get(&player).map(|(_, s)| *s)
    }
    pub fn take_all(&mut self) -> Vec<T> {
        self.0.drain().map(|(_, (t, _))| t).collect()
    }
    /// Removes the tasks of players that are not in `online`.
    pub fn take_absent(&mut self, online: &[u128]) -> Vec<T> {
        let gone: Vec<u128> = self
            .0
            .keys()
            .filter(|k| !online.contains(k))
            .copied()
            .collect();
        gone.into_iter().filter_map(|k| self.take(k)).collect()
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A player's task is restarted when it has not written for this many periods (it ended with
/// the old entity, for example after a respawn) ...
const STALE_PERIODS: u64 = 5;
/// ... but never sooner than this many milliseconds.
const STALE_MIN_MS: i64 = 10_000;

/// Whether a player's task looks dead: it has written nothing for a while after it started.
/// Pure, so it is tested without a server.
pub fn task_is_stale(
    started_ms: i64,
    last_write_ms: Option<i64>,
    now_ms: i64,
    period_ticks: u64,
) -> bool {
    let period_ms = i64::try_from(period_ticks.saturating_mul(50)).unwrap_or(i64::MAX);
    let limit = period_ms
        .saturating_mul(STALE_PERIODS as i64)
        .max(STALE_MIN_MS);
    let last = last_write_ms.unwrap_or(0).max(started_ms);
    now_ms.saturating_sub(last) > limit
}

/// Combines a fresh read with the previous values: a read that failed keeps the old value for
/// one period (a read can fail for a moment), but not longer, so a value that can no longer be
/// read disappears instead of staying for ever. `carried` of the result records which fields
/// are old. A statistic keeps its old value only while it is still configured.
pub fn merge_live(mut fresh: LiveData, old: Option<&LiveData>, configured: &[String]) -> LiveData {
    let Some(old) = old else {
        return fresh;
    };
    fresh.carried = 0;
    fresh.carried_statistics.clear();
    let mut bit = 0_u32;
    macro_rules! keep {
        ($($field:ident),*) => { $(
            if fresh.$field.is_none() && old.carried & (1 << bit) == 0 && old.$field.is_some() {
                fresh.$field.clone_from(&old.$field);
                fresh.carried |= 1 << bit;
            }
            bit += 1;
        )* };
    }
    keep!(
        health,
        max_health,
        food,
        saturation,
        xp_level,
        xp_progress,
        xp_total,
        air,
        fire_ticks,
        flying,
        sneaking,
        sprinting,
        selected_slot,
        held_item,
        held_amount
    );
    let _ = bit;
    for name in configured {
        if !fresh.statistics.contains_key(name)
            && !old.carried_statistics.contains(name)
            && let Some(value) = old.statistics.get(name)
        {
            fresh.statistics.insert(name.clone(), *value);
            fresh.carried_statistics.push(name.clone());
        }
    }
    fresh
}

/// The main-hand values from a successfully read slot: an empty hand answers `minecraft:air`
/// and 0, whether the SDK flags the stack as empty, names the air item, counts 0 or fails to
/// describe the stack at all. Otherwise a value that could not be read stays `None`.
pub fn held_from(
    empty: bool,
    kind: Option<String>,
    count: Option<u32>,
) -> (Option<String>, Option<u32>) {
    let air = empty
        || count == Some(0)
        || kind.as_deref() == Some("minecraft:air")
        || (kind.is_none() && count.is_none());
    if air {
        (Some("minecraft:air".to_owned()), Some(0))
    } else {
        (kind, count)
    }
}

/// A tick window from what the host reported for `asked` ticks. `None` when fewer ticks ran
/// than asked (the figures would describe a shorter time than their name says) or a figure is
/// not a finite, non-negative number. Pure, so it is tested without a server.
pub fn tick_window_from(
    asked: u32,
    stats: &soulshale_plugin::abi::server::TickWindowStats,
) -> Option<TickWindow> {
    if stats.ticks == 0 || stats.ticks < asked {
        return None;
    }
    let window = TickWindow {
        tps: stats.tps,
        mean: stats.mean,
        median: stats.median,
        p95: stats.p95,
        min: stats.min,
        max: stats.max,
    };
    [
        window.tps,
        window.mean,
        window.median,
        window.p95,
        window.min,
        window.max,
    ]
    .iter()
    .all(|v| v.is_finite() && *v >= 0.0)
    .then_some(window)
}

/// The server's memory and CPU use; every field is `None` when the read fails.
fn read_resources() -> ResourceData {
    soulshale_plugin::server::resources()
        .map(|r| ResourceData {
            memory_used: r.memory_used,
            memory_limit: r.memory_limit,
            cpu_used: r.cpu_used,
            cpu_cores: r.cpu_cores,
        })
        .unwrap_or_default()
}

/// Reads the window of the last `ticks` ticks from the server; `None` on an error or while
/// fewer ticks ran. Called once per refresh, never while a placeholder resolves.
fn read_tick_window(ticks: u32) -> Option<TickWindow> {
    let stats = soulshale_plugin::raw::server::tick_window(ticks, 0.5).ok()?;
    tick_window_from(ticks, &stats)
}

/// Reads one player on its owner. Every failed read leaves the field `None`.
fn read_live(ctx: &Ctx<'_>, uuid: Uuid, statistics: &[String], now: i64) -> LiveData {
    let player = ctx.player(uuid);
    let mut live = LiveData {
        health: player.health().ok(),
        max_health: player.max_health().ok(),
        food: player.food().ok(),
        saturation: player.saturation().ok(),
        xp_level: player.xp_level().ok(),
        xp_progress: player.xp_progress().ok(),
        xp_total: player.xp_total().ok(),
        air: player.air().ok(),
        fire_ticks: player.fire_ticks().ok(),
        flying: player.flying().ok(),
        sneaking: player.sneaking().ok(),
        sprinting: player.sprinting().ok(),
        selected_slot: player.selected_slot().ok(),
        updated_ms: now,
        ..LiveData::default()
    };
    // The slot names are those of `/item`: `weapon.mainhand` is the hand.
    if let Ok(stack) = player
        .slot("weapon.mainhand")
        .or_else(|_| player.slot("mainhand"))
    {
        let kind = stack.kind().and_then(|k| k.name()).ok();
        let count = stack.count().ok();
        (live.held_item, live.held_amount) = held_from(stack.is_empty(), kind, count);
    }
    for name in statistics {
        if let Ok(value) = player.statistic(name) {
            live.statistics.insert(name.clone(), value);
        }
    }
    live
}

impl Refresher {
    pub fn new(registry: Registry, snapshot: Snapshot) -> Self {
        Self {
            snapshot,
            registry,
            names: Mutex::default(),
            level: OnceLock::new(),
            protocol: OnceLock::new(),
            version: OnceLock::new(),
            started_ms: now_ms(),
            player_tasks: Mutex::default(),
        }
    }

    /// Starts (or restarts) the task that reads one player's live values every
    /// `snapshot.player_refresh_ticks` on the player's owner. The task follows the entity into
    /// other worlds and ends when it is removed. A failure is only logged in debug: the next
    /// refresh tries again.
    pub fn start_player_task(&self, uuid: Uuid) {
        let settings = self.registry.settings();
        let period = settings.snapshot.player_refresh_ticks.clamp(1, 1200);
        let statistics: Arc<Vec<String>> = Arc::new(
            settings
                .snapshot
                .statistics
                .iter()
                .filter_map(|n| normalize_statistic(n))
                .collect(),
        );
        let snapshot = self.snapshot.clone();
        let task = scheduler::every(Owner::of_entity(uuid), 1, period, move |ctx: &Ctx<'_>| {
            let now = now_ms();
            // Read first, lock afterwards: the snapshot is never held while the SDK works.
            let fresh = read_live(ctx, uuid, &statistics, now);
            let old = snapshot.player(uuid).and_then(|p| p.live);
            snapshot.set_live(uuid, merge_live(fresh, old.as_ref(), &statistics));
            Ok(())
        });
        match task {
            Ok(id) => {
                // Two starts at once (join and refresh, respawn and refresh) both get here:
                // the one that was replaced is cancelled, so no task is ever lost.
                let replaced = lock(&self.player_tasks).replace(uuid.to_u128(), id, now_ms());
                if let Some(old) = replaced {
                    let _ = old.cancel();
                }
                // The player may have left while the task was created.
                if self.snapshot.player(uuid).is_none() {
                    self.stop_player_task(uuid);
                }
            }
            Err(error) => {
                soulshale_plugin::debug!("could not start the player task: {error}");
            }
        }
    }

    /// Stops and forgets the task of a player.
    pub fn stop_player_task(&self, uuid: Uuid) {
        let task = lock(&self.player_tasks).take(uuid.to_u128());
        if let Some(id) = task {
            let _ = id.cancel();
        }
    }

    /// Stops every player task.
    pub fn stop_all_player_tasks(&self) {
        let tasks = lock(&self.player_tasks).take_all();
        for id in tasks {
            let _ = id.cancel();
        }
    }

    /// Restarts the task of every online player (after a reload changed the period or the
    /// statistics, and at enable).
    pub fn restart_player_tasks(&self) {
        self.stop_all_player_tasks();
        for player in self.snapshot.players() {
            self.start_player_task(player.uuid);
        }
    }

    /// Starts tasks for players that have none and restarts those that stopped writing.
    fn heal_player_tasks(&self, online: &[PlayerData], now: i64) {
        let period = self.registry.settings().snapshot.player_refresh_ticks;
        // Tasks of players that left (a quit that raced with a start) end here.
        let ids: Vec<u128> = online.iter().map(PlayerData::id).collect();
        let gone = lock(&self.player_tasks).take_absent(&ids);
        for id in gone {
            let _ = id.cancel();
        }
        for player in online {
            let started = lock(&self.player_tasks).started(player.id());
            let needs = match started {
                None => true,
                Some(started) => task_is_stale(
                    started,
                    player.live.as_ref().map(|l| l.updated_ms),
                    now,
                    period,
                ),
            };
            if needs {
                self.start_player_task(player.uuid);
            }
        }
    }

    /// Remembers the name of a world (a world-load event knows it).
    pub fn learn_world(&self, handle: WorldHandle, name: &str) {
        if !name.is_empty() {
            lock(&self.names).insert((handle.index, handle.generation), name.to_owned());
        }
    }

    fn level(&self) -> &str {
        self.level.get_or_init(|| {
            soulshale_plugin::server_rule("level-name")
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "world".to_owned())
        })
    }

    /// The name of a world: remembered, found by trying the usual names, or a stand-in.
    fn world_name(&self, world: World, environment: u32) -> String {
        let key = (world.0.index, world.0.generation);
        if let Some(name) = lock(&self.names).get(&key) {
            return name.clone();
        }
        let level = self.level().to_owned();
        let mut candidates = vec![
            level.clone(),
            format!("{level}_nether"),
            format!("{level}_the_end"),
        ];
        candidates.extend(
            self.registry
                .settings()
                .snapshot
                .world_names
                .iter()
                .cloned(),
        );
        let found = candidates
            .into_iter()
            .find(|name| World::find(name).is_ok_and(|w| w == world));
        let name = found.unwrap_or_else(|| match environment {
            0 => level,
            1 => format!("{level}_nether"),
            2 => format!("{level}_the_end"),
            _ => format!("world-{}", world.0.index),
        });
        lock(&self.names).insert(key, name.clone());
        name
    }

    /// Reads everything. Errors of single reads leave the old value in place.
    pub fn refresh(&self) {
        let started = now_ms();
        let positions = Player::positions().unwrap_or_default();

        let mut worlds = Vec::new();
        for world in World::all().unwrap_or_default() {
            let (mut environment, mut flags) = (0, 0);
            if world
                .info(|i| {
                    environment = i.environment;
                    flags = i.flags;
                })
                .is_err()
            {
                continue;
            }
            let weather = world.weather().ok();
            worlds.push(WorldData {
                name: self.world_name(world, environment),
                dimension: dimension_of_environment(environment).to_owned(),
                environment,
                loaded: flags & world_flag::LOADED != 0,
                time: world.time().unwrap_or(0),
                weather: weather.map_or(Weather::Clear, |w| Weather::from_id(w.weather)),
                raining: weather.is_some_and(|w| w.raining != 0),
                thundering: weather.is_some_and(|w| w.thundering != 0),
                players: positions
                    .iter()
                    .filter(|p| {
                        (p.world.index, p.world.generation) == (world.0.index, world.0.generation)
                    })
                    .count(),
                handle: (world.0.index, world.0.generation),
            });
        }

        if self.protocol.get().is_none()
            && let Ok(protocol) = soulshale_plugin::network::protocol_version()
        {
            let _ = self.protocol.set(protocol);
        }
        if self.version.get().is_none()
            && let Ok(v) = server::version()
        {
            let _ = self.version.set(VersionData {
                game: v.game,
                protocol: v.protocol,
                software: v.software,
                software_version: v.software_version,
            });
        }
        if let Ok(stats) = server::stats() {
            let previous = self.snapshot.server();
            // A plugin may change the MOTD at any time, so it is read at every refresh; a
            // failed read keeps the previous text.
            let (motd, motd_plain) = match server::motd() {
                Ok(text) => {
                    let flat = component::flatten(&text);
                    (Some(flat.formatted), Some(flat.plain))
                }
                Err(_) => (previous.motd.clone(), previous.motd_plain.clone()),
            };
            self.snapshot.set_server(ServerData {
                online: stats.online,
                max_players: stats.max_players,
                tps: stats.tps,
                mspt: stats.mspt,
                tick: stats.tick,
                tick_rate: stats.tick_rate,
                window_1m: read_tick_window(TICK_WINDOW_1M),
                window_5m: read_tick_window(TICK_WINDOW_5M),
                resources: read_resources(),
                motd,
                motd_plain,
                protocol: self.protocol.get().copied(),
                version: self.version.get().cloned(),
                started_at_ms: self.started_ms,
                refreshed_at_ms: started,
            });
        }

        let mut live = Vec::new();
        for player in Player::online().unwrap_or_default() {
            let uuid = player.uuid();
            let mut data = self
                .snapshot
                .player(uuid)
                .or_else(|| {
                    player
                        .name()
                        .ok()
                        .map(|name| PlayerData::new(uuid, &name, started))
                })
                .unwrap_or_else(|| PlayerData::new(uuid, "", started));
            let position = positions
                .iter()
                .find(|p| p.player.to_u128() == uuid.to_u128());
            fill_player(&mut data, player, position.copied(), &worlds);
            live.push(data);
        }
        self.snapshot.set_worlds(worlds);
        self.snapshot.apply_players(live, started);
        let current = self.snapshot.players();
        self.heal_player_tasks(&current, now_ms());
    }

    /// Reads one player now (after it joined).
    pub fn refresh_player(&self, uuid: Uuid) {
        let worlds = self.snapshot.worlds();
        let player = Player::new(uuid);
        let position = player.position().ok();
        self.snapshot.update_player(uuid, |data| {
            fill_player(data, player, position, &worlds);
        });
    }
}

fn fill_player(
    data: &mut PlayerData,
    player: Player,
    position: Option<soulshale_plugin::abi::players::PlayerPosition>,
    worlds: &[WorldData],
) {
    if let Ok(name) = player.display_name() {
        let flat = component::flatten(&name);
        // An empty answer keeps the previous name: a blank name helps nobody.
        if !flat.plain.is_empty() {
            data.display_name = flat.plain;
            data.display_name_formatted = flat.formatted;
        }
    }
    if let Ok(name) = player.list_name() {
        let flat = component::flatten(&name);
        if !flat.plain.is_empty() {
            data.list_name = flat.plain;
            data.list_name_formatted = flat.formatted;
        }
    }
    if let Ok(info) = player.info() {
        data.ping = info.ping;
        data.game_mode = info.game_mode;
        data.op_level = info.op_level;
    }
    if let Some(p) = position {
        data.x = p.pos.x;
        data.y = p.pos.y;
        data.z = p.pos.z;
        data.yaw = p.yaw;
        data.pitch = p.pitch;
        data.alive = p.flags & soulshale_plugin::abi::players::position_flag::ALIVE != 0;
        data.spectator = p.flags & soulshale_plugin::abi::players::position_flag::SPECTATOR != 0;
        let handle = (p.world.index, p.world.generation);
        if let Some(world) = worlds.iter().find(|w| w.handle == handle) {
            data.world = Some(world.name.clone());
            data.dimension = Some(world.dimension.clone());
        }
    }
}

/// Subscribes to the events that keep the snapshot exact.
pub fn register_events(
    load: &mut soulshale_plugin::Load<Placeholders, soulshale_plugin::Concurrent>,
) -> Result<()> {
    // The host the client typed is in the login event only; it comes before the join.
    load.on::<event::PlayerLogin>().handle(|this, _, e| {
        this.snapshot
            .note_handshake_host(e.player(), e.handshake_host(), now_ms());
        Ok(())
    })?;
    load.on::<event::PlayerJoin>().handle(|this, _, e| {
        let uuid = e.player();
        this.snapshot
            .upsert_player(PlayerData::new(uuid, e.name(), now_ms()));
        this.refresher.refresh_player(uuid);
        this.refresher.start_player_task(uuid);
        load_play_times(this.snapshot.clone(), uuid);
        Ok(())
    })?;
    load.on::<event::PlayerLeave>().handle(|this, _, e| {
        this.refresher.stop_player_task(e.player());
        this.snapshot.remove_player(e.player());
        Ok(())
    })?;
    // A respawn may replace the entity and end its task: start a fresh one. (A world change
    // keeps the entity and its owner follows it, so only a respawn needs this.)
    load.on::<event::PlayerRespawn>().handle(|this, _, e| {
        this.refresher.start_player_task(e.player());
        Ok(())
    })?;
    load.on::<event::PlayerLocaleChange>()
        .handle(|this, _, e| {
            this.snapshot.set_locale(e.player(), e.locale());
            Ok(())
        })?;
    load.on::<event::WorldLoad>().handle(|this, _, e| {
        this.refresher.learn_world(e.world(), e.folder());
        Ok(())
    })?;
    Ok(())
}

/// Reads first and last played from the player's data file on a background thread (it reads
/// a file, so it stays off the tick).
fn load_play_times(snapshot: Snapshot, uuid: Uuid) {
    let scheduled = scheduler::run_async(move || {
        if let Ok(Some(times)) = OfflinePlayer::of(uuid).play_times() {
            snapshot.update_player(uuid, |p| {
                p.first_played = Some(times.first_played);
                p.last_played = Some(times.last_played);
            });
        }
    });
    if let Err(error) = scheduled {
        soulshale_plugin::debug!("could not schedule reading play times: {error}");
    }
}

/// What a reload did.
#[derive(Clone, Debug, Default)]
pub struct ReloadReport {
    /// How many expansions are registered afterwards.
    pub expansions: usize,
    /// Problems found (bad config entries, expansions that could not be registered).
    pub warnings: Vec<String>,
}

impl Placeholders {
    /// Logs a message when `general.debug` is on.
    pub fn debug(&self, message: &str) {
        if self.registry.settings().general.debug {
            soulshale_plugin::info!("[debug] {message}");
        }
    }

    /// Starts the refresh task (after stopping a running one).
    pub fn start_refresh(&self) -> Result<()> {
        self.stop_refresh();
        self.refresher.restart_player_tasks();
        let ticks = self.registry.settings().snapshot.refresh_ticks;
        let refresher = self.refresher.clone();
        let id = scheduler::every(Owner::Global, 1, ticks, move |_: &Ctx<'_>| {
            if catch_unwind(AssertUnwindSafe(|| refresher.refresh())).is_err() {
                soulshale_plugin::error!("the snapshot refresh panicked");
            }
            Ok(())
        })?;
        *lock(&self.task) = Some(id);
        Ok(())
    }

    /// Stops the refresh task.
    pub fn stop_refresh(&self) {
        self.refresher.stop_all_player_tasks();
        let task: Option<TaskId> = lock(&self.task).take();
        if let Some(task) = task {
            let _ = task.cancel();
        }
    }

    /// Re-reads `config.toml`, rebuilds the non-persistent expansions (config-defined ones)
    /// and restarts the refresh task with the new interval.
    pub fn reload(&self) -> ReloadReport {
        // The SDK reads the file in `load`; asking again may be refused outside `load`, then
        // the values the server already holds are used.
        if let Err(error) = soulshale_plugin::raw::data::config_load(crate::settings::DEFAULTS) {
            soulshale_plugin::debug!("the config file was not re-read: {error}");
        }
        let settings = crate::settings::Settings::load(&self.config);
        let mut warnings = settings.warnings.clone();
        self.registry.set_settings(settings.clone());
        let removed = self.registry.unregister_non_persistent();
        self.debug(&format!(
            "removed {} non-persistent expansion(s)",
            removed.len()
        ));
        warnings.extend(crate::expansions::register_all(
            &self.registry,
            &settings,
            &self.snapshot,
        ));
        self.registry.apply_disabled();
        if let Err(error) = self.start_refresh() {
            warnings.push(format!("could not restart the refresh task: {error}"));
        }
        ReloadReport {
            expansions: self.registry.len(),
            warnings,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_empty_hand_is_air_and_zero() {
        let air = (Some("minecraft:air".to_owned()), Some(0));
        assert_eq!(held_from(true, None, None), air);
        assert_eq!(
            held_from(true, Some("minecraft:stone".into()), Some(3)),
            air
        );
        assert_eq!(held_from(false, Some("minecraft:air".into()), Some(1)), air);
        assert_eq!(
            held_from(false, Some("minecraft:stone".into()), Some(0)),
            air
        );
        assert_eq!(held_from(false, None, None), air);
        assert_eq!(
            held_from(false, Some("minecraft:stone".into()), Some(3)),
            (Some("minecraft:stone".to_owned()), Some(3))
        );
        assert_eq!(
            held_from(false, Some("minecraft:stone".into()), None),
            (Some("minecraft:stone".to_owned()), None)
        );
    }

    use super::*;

    #[test]
    fn a_task_is_stale_only_after_several_periods_and_the_minimum() {
        // Period 20 ticks = 1 s: the limit is the 10 s minimum.
        assert!(!task_is_stale(0, None, 10_000, 20));
        assert!(task_is_stale(0, None, 10_001, 20));
        // Writes keep it alive; the start counts when nothing was written.
        assert!(!task_is_stale(0, Some(50_000), 55_000, 20));
        assert!(!task_is_stale(60_000, None, 65_000, 20));
        // Period 1200 ticks = 60 s: five periods.
        assert!(!task_is_stale(0, Some(0), 300_000, 1200));
        assert!(task_is_stale(0, Some(0), 300_001, 1200));
        // A clock that went backwards or extreme periods never panic.
        assert!(!task_is_stale(100, Some(200), 0, 20));
        let _ = task_is_stale(i64::MIN, Some(i64::MAX), i64::MIN, u64::MAX);
    }

    #[test]
    fn an_old_value_is_kept_for_one_period_only() {
        let first = LiveData {
            health: Some(10.0),
            held_item: Some("minecraft:stone".into()),
            statistics: [("a".to_owned(), 1)].into(),
            ..LiveData::default()
        };
        let configured = vec!["a".to_owned()];
        let empty = || LiveData::default();
        let second = merge_live(empty(), Some(&first), &configured);
        assert_eq!(second.health, Some(10.0));
        assert_eq!(second.statistics.get("a"), Some(&1));
        // The second failure in a row drops it.
        let third = merge_live(empty(), Some(&second), &configured);
        assert_eq!(third.health, None);
        assert_eq!(third.held_item, None);
        assert!(third.statistics.is_empty());
        // A read that works in between starts the count again.
        let ok = LiveData {
            health: Some(8.0),
            ..LiveData::default()
        };
        let fourth = merge_live(ok, Some(&second), &configured);
        let fifth = merge_live(empty(), Some(&fourth), &configured);
        assert_eq!(fifth.health, Some(8.0));
        assert_eq!(merge_live(empty(), Some(&fifth), &configured).health, None);
    }

    #[test]
    fn the_task_book_replaces_and_forgets() {
        let mut book: TaskBook<u32> = TaskBook::default();
        assert_eq!(book.replace(1, 10, 0), None);
        // A second start for the same player hands back the first task to cancel.
        assert_eq!(book.replace(1, 11, 5), Some(10));
        assert_eq!(book.started(1), Some(5));
        assert_eq!(book.take(1), Some(11));
        assert_eq!(book.take(1), None);
        // Thousands of joins and quits leave nothing behind.
        for n in 0..5000_u128 {
            book.replace(n, n as u32, 0);
            if n % 2 == 0 {
                book.take(n);
            }
        }
        assert_eq!(book.len(), 2500);
        let gone = book.take_absent(&[1, 3]);
        assert_eq!(gone.len(), 2498);
        assert_eq!(book.len(), 2);
        assert_eq!(book.take_all().len(), 2);
        assert!(book.is_empty());
    }

    fn stats(ticks: u32) -> soulshale_plugin::abi::server::TickWindowStats {
        soulshale_plugin::abi::server::TickWindowStats {
            size: 0,
            ticks,
            tps: 19.9,
            mean: 10.0,
            median: 9.0,
            p95: 20.0,
            min: 1.0,
            max: 55.0,
            percentile: 0.5,
        }
    }

    #[test]
    fn a_tick_window_needs_all_its_ticks() {
        // Nothing ran yet, or fewer ticks than asked: unresolved.
        assert_eq!(tick_window_from(1200, &stats(0)), None);
        assert_eq!(tick_window_from(1200, &stats(1199)), None);
        assert_eq!(tick_window_from(6000, &stats(1200)), None);
        // The full window and more (a host that reports more than asked) resolve.
        let w = tick_window_from(1200, &stats(1200)).expect("window");
        assert_eq!((w.tps, w.mean, w.median), (19.9, 10.0, 9.0));
        assert_eq!((w.p95, w.min, w.max), (20.0, 1.0, 55.0));
        assert!(tick_window_from(1200, &stats(6000)).is_some());
        assert!(tick_window_from(6000, &stats(6000)).is_some());
        // Asking for no ticks still needs a tick to have run.
        assert_eq!(tick_window_from(0, &stats(0)), None);
        assert!(tick_window_from(0, &stats(1)).is_some());
    }

    #[test]
    fn a_tick_window_with_a_broken_figure_is_dropped() {
        for bad in [f64::NAN, f64::INFINITY, -1.0] {
            for field in 0..6 {
                let mut s = stats(1200);
                match field {
                    0 => s.tps = bad,
                    1 => s.mean = bad,
                    2 => s.median = bad,
                    3 => s.p95 = bad,
                    4 => s.min = bad,
                    _ => s.max = bad,
                }
                assert_eq!(tick_window_from(1200, &s), None, "{field} {bad}");
            }
        }
        // Zero figures are real.
        let mut s = stats(1200);
        s.min = 0.0;
        assert!(tick_window_from(1200, &s).is_some());
    }

    #[test]
    fn a_failed_read_keeps_the_old_value() {
        let old = LiveData {
            health: Some(10.0),
            food: Some(3),
            held_item: Some("minecraft:stone".into()),
            statistics: [("a".to_owned(), 1), ("gone".to_owned(), 2)].into(),
            updated_ms: 1,
            ..LiveData::default()
        };
        let fresh = LiveData {
            health: Some(5.0),
            statistics: [("b".to_owned(), 9)].into(),
            updated_ms: 2,
            ..LiveData::default()
        };
        let configured = vec!["a".to_owned(), "b".to_owned()];
        let merged = merge_live(fresh.clone(), Some(&old), &configured);
        assert_eq!(merged.health, Some(5.0));
        assert_eq!(merged.food, Some(3));
        assert_eq!(merged.held_item.as_deref(), Some("minecraft:stone"));
        assert_eq!(merged.updated_ms, 2);
        assert_eq!(merged.statistics.get("a"), Some(&1));
        assert_eq!(merged.statistics.get("b"), Some(&9));
        assert!(!merged.statistics.contains_key("gone"));
        assert_eq!(merge_live(fresh.clone(), None, &configured), fresh);
    }
}
