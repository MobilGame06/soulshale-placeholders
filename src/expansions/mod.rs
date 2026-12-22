//! The built-in expansions, in four groups. Each group folder exposes
//! `all(settings, snapshot) -> Vec<Arc<dyn Expansion>>`; [`register_all`] registers them.
//!
//! * `game`: `player`, `server`, `world`, `time` (game agent);
//! * `util`: `math`, `formatter`, `string`, `progress`, `changeoutput`, `random`, `animation`
//!   (util agent);
//! * `data`: `custom`, `parseother`, `playerlist`, `rel` (data agent);
//! * `services`: `groups`, `economy` and friends over the host contracts (services agent).

use std::sync::Arc;

use crate::engine::{Expansion, Registry};
use crate::settings::Settings;
use crate::snapshot::Snapshot;

#[cfg(test)]
mod edge_tests;

pub mod data;
pub mod game;
pub mod services;
pub mod util;

/// The owner name of built-in expansions in the registry.
pub const OWNER: &str = "builtin";

/// Every built-in expansion of every group.
pub fn all(settings: &Settings, snapshot: &Snapshot) -> Vec<Arc<dyn Expansion>> {
    let mut list = Vec::new();
    list.extend(game::all(settings, snapshot));
    list.extend(util::all(settings, snapshot));
    list.extend(data::all(settings, snapshot));
    list.extend(services::all(settings, snapshot));
    list
}

/// Registers the built-in expansions. A persistent expansion that is registered already (a
/// reload) is kept as it is; the rest are registered again. Problems are returned as text for
/// the log.
pub fn register_all(registry: &Registry, settings: &Settings, snapshot: &Snapshot) -> Vec<String> {
    let mut problems = Vec::new();
    for expansion in all(settings, snapshot) {
        if expansion.persist() && registry.contains(expansion.identifier()) {
            continue;
        }
        let id = expansion.identifier().to_owned();
        if let Err(error) = registry.register(expansion, OWNER) {
            problems.push(format!("expansion \"{id}\": {error}"));
        }
    }
    problems
}
