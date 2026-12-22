//! The pure core: parsing, expansions and the registry, formatting. Nothing here calls the
//! server, so all of it is unit tested.

pub mod expansion;
pub mod format;
pub mod parse;

#[cfg(test)]
mod edge;

pub use expansion::{
    Bridge, Context, Expansion, ExpansionInfo, Fallback, RegisterError, Registry, valid_identifier,
};
