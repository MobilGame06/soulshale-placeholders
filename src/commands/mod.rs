//! `/papi` (owned by the commands agent).
//!
//! The core only calls [`register`] from `Plugin::load`; commands must be added there because
//! the SDK registers command trees through `Load`.

use soulshale_plugin::{Concurrent, Load, Result};

use crate::state::Placeholders;

/// Registers the commands. Stub: the commands agent fills it in.
pub fn register(_load: &mut Load<Placeholders, Concurrent>) -> Result<()> {
    Ok(())
}
