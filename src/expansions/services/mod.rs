//! The `services` group: groups, economy and friends over the host contracts.
//!
//! // owned by the services agent. Replace the body of `all`; add one file per expansion.

use std::sync::Arc;

use crate::engine::Expansion;
use crate::settings::Settings;
use crate::snapshot::Snapshot;

/// The expansions of this group.
pub fn all(_settings: &Settings, _snapshot: &Snapshot) -> Vec<Arc<dyn Expansion>> {
    Vec::new()
}
