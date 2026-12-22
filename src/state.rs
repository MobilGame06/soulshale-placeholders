//! The plugin's shared state.

use std::sync::{Mutex, MutexGuard};

use soulshale_plugin::Config;
use soulshale_plugin::scheduler::TaskId;

use crate::engine::Registry;
use crate::lifecycle::Refresher;
use crate::snapshot::Snapshot;
use std::sync::Arc;

/// Everything the handlers and commands share. All pieces are cheap to clone or behind `Arc`.
pub struct Placeholders {
    /// The expansions and the text resolver.
    pub registry: Registry,
    /// The copy of player and server data that placeholders read.
    pub snapshot: Snapshot,
    /// The plugin's `config.toml`.
    pub config: Config,
    /// Reads the server into the snapshot.
    pub refresher: Arc<Refresher>,
    /// The running refresh task, if any.
    pub task: Mutex<Option<TaskId>>,
}

/// Locks a mutex and keeps going if another thread panicked while holding it.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_survives_a_poisoned_mutex() {
        let m = std::sync::Arc::new(Mutex::new(1));
        let m2 = m.clone();
        let _ = std::thread::spawn(move || {
            let _guard = m2.lock().unwrap();
            panic!("poison");
        })
        .join();
        assert_eq!(*lock(&m), 1);
    }
}
