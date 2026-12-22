//! The bridge to the Soulshale host.
//!
//! Every enabled expansion registers its namespace with the host
//! (`services::register_placeholders`), so `%player_name%` in any plugin's text resolves
//! through this plugin. The host resolves one level and never rescans; our provider closure
//! first resolves `{}` placeholders nested in the parameters, which is the added value. In
//! the other direction, namespaces this plugin does not hold are asked from the host
//! (`services::placeholder`), so other plugins' namespaces (`perms`)
//! work inside nested resolution too. The depth counter of the registry bounds every loop
//! that goes through the host and back.

use std::sync::Arc;

use soulshale_plugin::services::{self, ServicePriority};

use crate::engine::{Bridge, Registry};

/// Registers expansions' namespaces with the host.
struct HostBridge;

impl Bridge for HostBridge {
    fn attach(&self, registry: &Registry, identifier: &str) -> bool {
        let registry = registry.clone();
        let namespace = identifier.to_owned();
        let result = services::register_placeholders(
            identifier,
            ServicePriority::Normal,
            move |player, params| registry.host_value(&namespace, params, player),
        );
        if let Err(error) = result {
            soulshale_plugin::warn!(
                "could not register the placeholder namespace \"{identifier}\": {error}"
            );
            return false;
        }
        true
    }

    fn detach(&self, identifier: &str) {
        if let Err(error) = services::unregister_placeholders(identifier) {
            soulshale_plugin::debug!(
                "could not remove the placeholder namespace \"{identifier}\": {error}"
            );
        }
    }
}

/// Connects a registry to the host: its namespaces are registered and removed with the host
/// as expansions come and go, and unknown namespaces are asked from the host.
pub fn install(registry: &Registry) {
    registry.set_fallback(Arc::new(|namespace, params, player| {
        services::placeholder(namespace, params, player)
            .ok()
            .flatten()
    }));
    registry.set_bridge(Arc::new(HostBridge));
}
