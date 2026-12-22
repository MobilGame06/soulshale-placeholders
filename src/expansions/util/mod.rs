//! The `util` group: math, formatter, string, progress, changeoutput, random, animation.
//!
//! // owned by the util agent. Replace the body of `all`; add one file per expansion.

use std::sync::Arc;

use crate::engine::Expansion;
use crate::settings::Settings;
use crate::snapshot::Snapshot;

/// The expansions of this group.
pub fn all(_settings: &Settings, _snapshot: &Snapshot) -> Vec<Arc<dyn Expansion>> {
    Vec::new()
}
