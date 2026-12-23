//! Soulshale Placeholders: a PlaceholderAPI for Soulshale. Built-in expansions, nested and
//! relational placeholders, formatting, config-defined placeholders, `/papi` commands and a
//! text API.
//!
//! The pure logic lives in [`engine`] (parser, expansions, registry, formatting) and
//! [`snapshot`] and is unit tested without a server. The rest wires it to the plugin SDK:
//!
//! * [`host`]: registers every expansion's namespace with the server and asks the server about
//!   namespaces of other plugins;
//! * [`lifecycle`]: keeps the snapshot of player and server data fresh, reloads;
//! * [`expansions`]: the built-in expansions, in four groups;
//! * [`api`]: the text API (`parse`, `parse_bracket`, `parse_relational`, `contains`).
//!
//! The plugin is optional everywhere: no other plugin needs it, and it needs no other plugin.

#![forbid(unsafe_code)]

pub mod api;
pub mod commands;
pub mod component;
pub mod engine;
pub mod expansions;
pub mod host;
pub mod lang;
pub mod lifecycle;
pub mod settings;
pub mod snapshot;
pub mod state;

use std::sync::Arc;

use soulshale_plugin::prelude::*;
use soulshale_plugin::{Concurrent, ConcurrentPlugin};

use crate::engine::Registry;
use crate::lifecycle::Refresher;
use crate::settings::Settings;
use crate::snapshot::Snapshot;
use crate::state::Placeholders;

impl ConcurrentPlugin for Placeholders {
    fn load(load: &mut Load<Self, Concurrent>) -> Result<Self> {
        let config = load.config(settings::DEFAULTS)?;
        let settings = Settings::load(&config);
        for warning in &settings.warnings {
            soulshale_plugin::warn!("config: {warning}");
        }
        let snapshot = Snapshot::new();
        let registry = Registry::new(settings.clone(), snapshot.clone());
        registry.set_error_log(Arc::new(|message| {
            soulshale_plugin::error!("{message}");
        }));
        host::install(&registry);
        for problem in expansions::register_all(&registry, &settings, &snapshot) {
            soulshale_plugin::warn!("{problem}");
        }
        api::install(registry.clone());

        let placeholders = Placeholders {
            refresher: Arc::new(Refresher::new(registry.clone(), snapshot.clone())),
            registry,
            snapshot,
            config,
            task: std::sync::Mutex::default(),
        };
        lifecycle::register_events(load)?;
        // The SDK registers command trees through `Load`, so this happens here, not in `enable`.
        commands::register(load)?;
        Ok(placeholders)
    }

    fn enable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        self.refresher.refresh();
        self.start_refresh()?;
        soulshale_plugin::info!(
            "{} expansion(s) registered",
            self.registry.list().iter().filter(|e| e.enabled).count()
        );
        Ok(())
    }

    fn disable(&self, _ctx: &Ctx<'_>) -> Result<()> {
        self.stop_refresh();
        self.registry.clear();
        api::uninstall();
        Ok(())
    }
}

soulshale_plugin::export_plugin!(concurrent Placeholders);
