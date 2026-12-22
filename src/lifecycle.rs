//! Joining, leaving, the refresh of the snapshot and reload.
//!
//! The refresh reads only what the SDK documents as readable from any thread (ABI owner
//! `[global]`): server statistics, worlds, player info and positions. It runs as a task on the
//! global owner; join, quit and locale events keep the snapshot exact in between.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, OnceLock};

use soulshale_plugin::abi::worlds::world_flag;
use soulshale_plugin::scheduler::{self, TaskId};
use soulshale_plugin::{
    Ctx, OfflinePlayer, Owner, Player, Result, Uuid, World, WorldHandle, event, server,
};

use crate::engine::Registry;
use crate::engine::expansion::now_ms;
use crate::snapshot::{
    PlayerData, ServerData, Snapshot, Weather, WorldData, dimension_of_environment,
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
    started_ms: i64,
}

impl Refresher {
    pub fn new(registry: Registry, snapshot: Snapshot) -> Self {
        Self {
            snapshot,
            registry,
            names: Mutex::default(),
            level: OnceLock::new(),
            protocol: OnceLock::new(),
            started_ms: now_ms(),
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
        if let Ok(stats) = server::stats() {
            let previous = self.snapshot.server();
            self.snapshot.set_server(ServerData {
                online: stats.online,
                max_players: stats.max_players,
                tps: stats.tps,
                mspt: stats.mspt,
                tick: stats.tick,
                tick_rate: stats.tick_rate,
                motd: previous.motd,
                protocol: self.protocol.get().copied(),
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
    load.on::<event::PlayerJoin>().handle(|this, _, e| {
        let uuid = e.player();
        this.snapshot
            .upsert_player(PlayerData::new(uuid, e.name(), now_ms()));
        this.refresher.refresh_player(uuid);
        load_play_times(this.snapshot.clone(), uuid);
        Ok(())
    })?;
    load.on::<event::PlayerLeave>().handle(|this, _, e| {
        this.snapshot.remove_player(e.player());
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
