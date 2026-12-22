//! Expansions and the registry that resolves text through them.
//!
//! An [`Expansion`] answers the placeholders of one namespace (`%player_name%` asks the
//! `player` expansion for `name`). The [`Registry`] holds them, resolves text (with nesting,
//! see [`crate::engine::parse`]) and optionally bridges to the host:
//!
//! * a [`Bridge`] registers and removes each namespace with the server;
//! * a [`Fallback`] asks the server about namespaces this registry does not hold, so other
//!   plugins' namespaces (`perms`, ...) also work inside our nested resolution.
//!
//! The depth of nested resolution is carried by [`Context::depth`] and, across calls that go
//! through the host and come back, by a thread-local counter, so a cycle ends at
//! `max_depth` whichever way it goes. An expansion that panics is logged once and answers
//! nothing; it never takes the server down.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard, TryLockError};

use soulshale_plugin::Uuid;

use crate::engine::{format, parse};
use crate::settings::Settings;
use crate::snapshot::Snapshot;

/// The answers of one namespace.
pub trait Expansion: Send + Sync + 'static {
    /// The namespace: lower case, `[a-z0-9.-]`, 1 to 64 bytes, no `_`.
    fn identifier(&self) -> &str;
    /// Who wrote it.
    fn author(&self) -> &str;
    /// Its version.
    fn version(&self) -> &str;
    /// What it is for (one line).
    fn description(&self) -> &str {
        ""
    }
    /// Whether it survives `/papi reload`. Expansions built from the config return false
    /// and are built again.
    fn persist(&self) -> bool {
        true
    }
    /// The placeholders it offers, for `/papi info`, written like `%player_name%`.
    fn placeholders(&self) -> Vec<String>;
    /// The value for `params` (what follows `<identifier>_`, empty for `%<identifier>%`).
    ///
    /// `None` means "not mine": the text stays as written. `Some("")` means "replace with
    /// nothing". `params` have their nested `{}` placeholders resolved already.
    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String>;
}

thread_local! {
    static DEPTH: Cell<usize> = const { Cell::new(0) };
}

/// The nesting depth of the resolve running on this thread (0 when none).
pub fn current_depth() -> usize {
    DEPTH.with(Cell::get)
}

struct DepthGuard(usize);

fn enter_depth(depth: usize) -> DepthGuard {
    DepthGuard(DEPTH.with(|d| d.replace(depth)))
}

impl Drop for DepthGuard {
    fn drop(&mut self) {
        DEPTH.with(|d| d.set(self.0));
    }
}

/// What an expansion sees of the request.
pub struct Context<'a> {
    /// The player the text is for; `None` for console text.
    pub player: Option<Uuid>,
    /// The second player of a relational placeholder.
    pub other: Option<Uuid>,
    /// How deeply nested this request is; the first level is 0.
    pub depth: usize,
    registry: &'a Registry,
}

impl Context<'_> {
    /// The read-only copy of player and server data.
    pub fn snapshot(&self) -> &Snapshot {
        &self.registry.0.snapshot
    }

    /// The current settings.
    pub fn settings(&self) -> Arc<Settings> {
        self.registry.settings()
    }

    /// The registry, for expansions that list or ask others.
    pub fn registry(&self) -> &Registry {
        self.registry
    }

    /// Resolves `%...%` and `{...}` placeholders in `text` for the same players, one level
    /// deeper. At the depth limit the text comes back unchanged.
    pub fn resolve(&self, text: &str) -> String {
        self.resolve_with(self.player, self.other, text)
    }

    /// [`Context::resolve`] for other players (`parseother` uses this).
    pub fn resolve_with(&self, player: Option<Uuid>, other: Option<Uuid>, text: &str) -> String {
        self.registry
            .resolve_at(parse::Syntax::Both, self.depth + 1, player, other, text)
    }

    /// The value of one placeholder, one level deeper: `value("player", "name")`.
    pub fn value(&self, identifier: &str, params: &str) -> Option<String> {
        self.registry
            .value_at(self.depth + 1, identifier, params, self.player, self.other)
    }

    /// The configured word for a boolean.
    pub fn bool_text(&self, value: bool) -> String {
        self.registry.settings().bool_text(value).to_owned()
    }

    /// Now, in milliseconds since the epoch.
    pub fn now_ms(&self) -> i64 {
        now_ms()
    }
}

/// Now, in milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// Why an expansion was not registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterError {
    /// The identifier is not 1 to 64 characters of `[a-z0-9.-]`.
    InvalidIdentifier(String),
    /// Another owner registered the identifier already.
    Duplicate { identifier: String, owner: String },
}

impl std::fmt::Display for RegisterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidIdentifier(id) => write!(
                f,
                "invalid identifier \"{id}\" (use 1 to 64 of a-z, 0-9, '.', '-')"
            ),
            Self::Duplicate { identifier, owner } => {
                write!(f, "\"{identifier}\" is registered by {owner} already")
            }
        }
    }
}

impl std::error::Error for RegisterError {}

/// Whether `id` can be a namespace.
pub fn valid_identifier(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-'))
}

/// Metadata of a registered expansion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpansionInfo {
    pub identifier: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub persist: bool,
    pub placeholders: Vec<String>,
    /// Who registered it (`builtin`, `custom`, a plugin id, ...).
    pub owner: String,
    /// False when it is switched off.
    pub enabled: bool,
}

/// Connects the registry to the host: called when a namespace becomes (un)available.
pub trait Bridge: Send + Sync {
    /// Makes `identifier` answer on the host. Returns false when the host refused: the registry
    /// then does not count the namespace as attached and tries again at the next change.
    fn attach(&self, registry: &Registry, identifier: &str) -> bool;
    /// Removes the host registration of `identifier`.
    fn detach(&self, identifier: &str);
}

/// Asks the host about a namespace this registry does not hold: `(identifier, params,
/// player)`.
pub type Fallback = Arc<dyn Fn(&str, &str, Option<Uuid>) -> Option<String> + Send + Sync>;

/// Receives messages about expansion failures.
pub type ErrorLog = Arc<dyn Fn(&str) + Send + Sync>;

struct Entry {
    expansion: Arc<dyn Expansion>,
    owner: String,
    enabled: bool,
    /// Set once a panic was logged.
    warned: Arc<AtomicBool>,
}

struct Inner {
    entries: RwLock<BTreeMap<String, Entry>>,
    snapshot: Snapshot,
    settings: RwLock<Arc<Settings>>,
    bridge: RwLock<Option<Arc<dyn Bridge>>>,
    fallback: RwLock<Option<Fallback>>,
    log: RwLock<Option<ErrorLog>>,
    /// The namespaces attached to the host bridge. The lock is the bridge lock: whoever holds
    /// it is the only one talking to the host. It is only ever taken with `try_lock` (see
    /// [`Registry::sync_bridge`]) except in [`Registry::set_bridge`], and never while an
    /// expansion runs, so a provider that mutates the registry cannot deadlock on it.
    bridged: Mutex<BTreeSet<String>>,
    /// Set after every change of `entries`; cleared by the thread that reconciles the host.
    dirty: AtomicBool,
}

/// The most reconcile passes one call to [`Registry::sync_bridge`] makes.
const MAX_RECONCILE_PASSES: u32 = 1000;

fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(|e| e.into_inner())
}

fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(|e| e.into_inner())
}

/// The expansions and the text resolver. Cloning shares the same registry.
#[derive(Clone)]
pub struct Registry(Arc<Inner>);

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Registry")
            .field("expansions", &read(&self.0.entries).len())
            .finish()
    }
}

impl Registry {
    /// An empty registry.
    pub fn new(settings: Settings, snapshot: Snapshot) -> Self {
        Self(Arc::new(Inner {
            entries: RwLock::default(),
            snapshot,
            settings: RwLock::new(Arc::new(settings)),
            bridge: RwLock::default(),
            fallback: RwLock::default(),
            log: RwLock::default(),
            bridged: Mutex::default(),
            dirty: AtomicBool::new(false),
        }))
    }

    // Wiring.

    /// Sets the host bridge. Expansions registered before are attached now.
    pub fn set_bridge(&self, bridge: Arc<dyn Bridge>) {
        {
            let mut bridged = self.0.bridged.lock().unwrap_or_else(|e| e.into_inner());
            *write(&self.0.bridge) = Some(bridge);
            // A new bridge knows none of our namespaces.
            bridged.clear();
        }
        self.sync_bridge();
    }

    /// Sets what unknown namespaces are asked.
    pub fn set_fallback(&self, fallback: Fallback) {
        *write(&self.0.fallback) = Some(fallback);
    }

    /// Sets where expansion failures are reported.
    pub fn set_error_log(&self, log: ErrorLog) {
        *write(&self.0.log) = Some(log);
    }

    fn report(&self, message: &str) {
        let log = read(&self.0.log).clone();
        match log {
            Some(log) => log(message),
            None => eprintln!("soulshale-placeholders: {message}"),
        }
    }

    /// Brings the host in line with the entries: every enabled namespace attached, every
    /// other one detached. The final host state always equals the final entry state.
    ///
    /// Every mutation calls this after it changed `entries` (and dropped that lock). The
    /// thread that gets the bridge lock reconciles until nobody marked the state dirty again;
    /// a thread that does not get it returns at once, because the holder will see its dirty
    /// mark. Nobody ever waits for the bridge lock, so a host that waits for an in-flight
    /// provider while we call it, a provider that registers or removes expansions, and a
    /// bridge that calls back into the registry cannot deadlock (the same thread fails
    /// `try_lock` and leaves the work to the outer call).
    fn sync_bridge(&self) {
        self.0.dirty.store(true, Ordering::SeqCst);
        let mut passes = 0_u32;
        loop {
            let mut bridged = match self.0.bridged.try_lock() {
                Ok(guard) => guard,
                Err(TryLockError::Poisoned(e)) => e.into_inner(),
                Err(TryLockError::WouldBlock) => return,
            };
            while self.0.dirty.swap(false, Ordering::SeqCst) {
                self.reconcile(&mut bridged);
                passes += 1;
                if passes >= MAX_RECONCILE_PASSES {
                    // A bridge that changes the registry on every call would never end.
                    soulshale_plugin::warn!("the host bridge keeps changing the registry");
                    return;
                }
            }
            drop(bridged);
            // A mutation may have marked the state between the last check and the unlock,
            // when its own `try_lock` failed: pick it up.
            if !self.0.dirty.load(Ordering::SeqCst) {
                return;
            }
        }
    }

    fn reconcile(&self, bridged: &mut BTreeSet<String>) {
        let Some(bridge) = read(&self.0.bridge).clone() else {
            return;
        };
        let wanted: BTreeSet<String> = read(&self.0.entries)
            .iter()
            .filter(|(_, e)| e.enabled)
            .map(|(id, _)| id.clone())
            .collect();
        let stale: Vec<String> = bridged.difference(&wanted).cloned().collect();
        for id in stale {
            bridged.remove(&id);
            bridge.detach(&id);
        }
        for id in wanted {
            // Each namespace is tried once per pass: a refusing host costs one call per
            // change of the registry, not a loop. A refused namespace is not claimed.
            if !bridged.contains(&id) && bridge.attach(self, &id) {
                bridged.insert(id);
            }
        }
    }

    // Settings and data.

    /// The current settings.
    pub fn settings(&self) -> Arc<Settings> {
        read(&self.0.settings).clone()
    }

    /// Replaces the settings (reload). Switches expansions on or off as `disabled` says.
    pub fn set_settings(&self, settings: Settings) {
        *write(&self.0.settings) = Arc::new(settings);
        self.apply_disabled();
    }

    /// The snapshot of player and server data.
    pub fn snapshot(&self) -> &Snapshot {
        &self.0.snapshot
    }

    // Registration.

    /// Registers an expansion for `owner`. The same owner replaces its own earlier one; a
    /// different owner is refused. An expansion that the config lists as disabled starts
    /// disabled.
    pub fn register(
        &self,
        expansion: Arc<dyn Expansion>,
        owner: &str,
    ) -> Result<(), RegisterError> {
        let identifier = expansion.identifier().to_owned();
        if !valid_identifier(&identifier) {
            return Err(RegisterError::InvalidIdentifier(identifier));
        }
        let enabled = !self.settings().is_disabled(&identifier);
        {
            let mut entries = write(&self.0.entries);
            if let Some(old) = entries.get(&identifier)
                && old.owner != owner
            {
                return Err(RegisterError::Duplicate {
                    identifier,
                    owner: old.owner.clone(),
                });
            }
            entries.insert(
                identifier.clone(),
                Entry {
                    expansion,
                    owner: owner.to_owned(),
                    enabled,
                    warned: Arc::new(AtomicBool::new(false)),
                },
            );
        }
        self.sync_bridge();
        Ok(())
    }

    /// Removes an expansion; false when it was not registered.
    pub fn unregister(&self, identifier: &str) -> bool {
        let identifier = identifier.to_ascii_lowercase();
        let removed = write(&self.0.entries).remove(&identifier).is_some();
        if removed {
            self.sync_bridge();
        }
        removed
    }

    /// Removes every expansion (the plugin is disabling).
    pub fn clear(&self) {
        write(&self.0.entries).clear();
        self.sync_bridge();
    }

    /// Removes the expansions that do not [`persist`](Expansion::persist); returns their
    /// identifiers.
    pub fn unregister_non_persistent(&self) -> Vec<String> {
        let ids: Vec<String> = read(&self.0.entries)
            .iter()
            .filter(|(_, e)| !e.expansion.persist())
            .map(|(id, _)| id.clone())
            .collect();
        for id in &ids {
            self.unregister(id);
        }
        ids
    }

    /// Switches an expansion on or off; false when it is not registered. A switched-off
    /// expansion answers nothing and its namespace is removed from the host.
    pub fn set_enabled(&self, identifier: &str, enabled: bool) -> bool {
        let identifier = identifier.to_ascii_lowercase();
        let changed = {
            let mut entries = write(&self.0.entries);
            match entries.get_mut(&identifier) {
                Some(entry) => {
                    entry.enabled = enabled;
                    true
                }
                None => false,
            }
        };
        if changed {
            self.sync_bridge();
        }
        changed
    }

    /// Applies the config's `disabled` list: listed expansions are switched off, the others
    /// on.
    pub fn apply_disabled(&self) {
        let settings = self.settings();
        for info in self.list() {
            let enabled = !settings.is_disabled(&info.identifier);
            if enabled != info.enabled {
                self.set_enabled(&info.identifier, enabled);
            }
        }
    }

    // Queries.

    /// An expansion by identifier (also when switched off).
    pub fn get(&self, identifier: &str) -> Option<Arc<dyn Expansion>> {
        read(&self.0.entries)
            .get(&identifier.to_ascii_lowercase())
            .map(|e| e.expansion.clone())
    }

    /// Metadata of one expansion.
    pub fn info(&self, identifier: &str) -> Option<ExpansionInfo> {
        let (expansion, owner, enabled) = {
            let entries = read(&self.0.entries);
            let entry = entries.get(&identifier.to_ascii_lowercase())?;
            (entry.expansion.clone(), entry.owner.clone(), entry.enabled)
        };
        Some(describe(&expansion, owner, enabled))
    }

    /// Metadata of every expansion, sorted by identifier.
    pub fn list(&self) -> Vec<ExpansionInfo> {
        let entries: Vec<_> = read(&self.0.entries)
            .values()
            .map(|e| (e.expansion.clone(), e.owner.clone(), e.enabled))
            .collect();
        entries
            .into_iter()
            .map(|(expansion, owner, enabled)| describe(&expansion, owner, enabled))
            .collect()
    }

    /// Whether an identifier is registered.
    pub fn contains(&self, identifier: &str) -> bool {
        read(&self.0.entries).contains_key(&identifier.to_ascii_lowercase())
    }

    /// How many expansions are registered.
    pub fn len(&self) -> usize {
        read(&self.0.entries).len()
    }

    /// Whether no expansion is registered.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    // Resolving.

    /// Resolves `%identifier_params%` placeholders (with `{}` placeholders nested in their
    /// parameters). `{}` placeholders outside of `%...%` stay.
    pub fn resolve_text(&self, player: Option<Uuid>, other: Option<Uuid>, text: &str) -> String {
        self.resolve_at(parse::Syntax::Percent, current_depth(), player, other, text)
    }

    /// Resolves `{identifier_params}` placeholders.
    pub fn resolve_brackets(
        &self,
        player: Option<Uuid>,
        other: Option<Uuid>,
        text: &str,
    ) -> String {
        self.resolve_at(parse::Syntax::Bracket, current_depth(), player, other, text)
    }

    /// Resolves both syntaxes in one pass.
    pub fn resolve_all(&self, player: Option<Uuid>, other: Option<Uuid>, text: &str) -> String {
        self.resolve_at(parse::Syntax::Both, current_depth(), player, other, text)
    }

    /// The value of one placeholder, for the registry's own expansions and, for unknown
    /// namespaces, the host. `params` are used as given.
    pub fn value(&self, identifier: &str, params: &str, player: Option<Uuid>) -> Option<String> {
        self.value_at(current_depth(), identifier, params, player, None)
    }

    /// The call a host provider makes for a namespace of this registry: nested `{}`
    /// placeholders in `params` are resolved first.
    pub fn host_value(
        &self,
        identifier: &str,
        params: &str,
        player: Option<Uuid>,
    ) -> Option<String> {
        let depth = current_depth();
        if depth > self.settings().general.max_depth {
            return None;
        }
        let params = if params.contains(['{', '\\']) {
            self.resolve_at(parse::Syntax::Bracket, depth, player, None, params)
        } else {
            params.to_owned()
        };
        self.value_at(depth, identifier, &params, player, None)
    }

    /// Turns `&` codes into colours when the config says so.
    pub fn finish(&self, text: &str) -> String {
        if self.settings().format.translate_colors {
            format::colorize(text)
        } else {
            text.to_owned()
        }
    }

    fn resolve_at(
        &self,
        syntax: parse::Syntax,
        depth: usize,
        player: Option<Uuid>,
        other: Option<Uuid>,
        text: &str,
    ) -> String {
        let settings = self.settings();
        if depth > settings.general.max_depth {
            return text.to_owned();
        }
        parse::resolve(
            text,
            syntax,
            &settings.parse_options(),
            &mut |id, params| self.value_at(depth, id, params, player, other),
        )
    }

    fn value_at(
        &self,
        depth: usize,
        identifier: &str,
        params: &str,
        player: Option<Uuid>,
        other: Option<Uuid>,
    ) -> Option<String> {
        if depth > self.settings().general.max_depth {
            return None;
        }
        let identifier = identifier.to_ascii_lowercase();
        let found = {
            let entries = read(&self.0.entries);
            entries.get(&identifier).map(|entry| {
                (
                    entry.enabled.then(|| entry.expansion.clone()),
                    entry.warned.clone(),
                )
            })
        };
        let _guard = enter_depth(depth + 1);
        match found {
            Some((None, _)) => None,
            Some((Some(expansion), warned)) => {
                let cx = Context {
                    player,
                    other,
                    depth,
                    registry: self,
                };
                match catch_unwind(AssertUnwindSafe(|| expansion.request(&cx, params))) {
                    Ok(value) => value,
                    Err(payload) => {
                        if !warned.swap(true, Ordering::Relaxed) {
                            self.report(&format!(
                                "expansion \"{identifier}\" panicked: {}; it answers nothing for \
                                 this request (further panics are not logged)",
                                panic_message(payload.as_ref())
                            ));
                        }
                        None
                    }
                }
            }
            None => {
                let fallback = read(&self.0.fallback).clone()?;
                catch_unwind(AssertUnwindSafe(|| fallback(&identifier, params, player)))
                    .ok()
                    .flatten()
            }
        }
    }
}

fn describe(expansion: &Arc<dyn Expansion>, owner: String, enabled: bool) -> ExpansionInfo {
    ExpansionInfo {
        identifier: expansion.identifier().to_owned(),
        author: expansion.author().to_owned(),
        version: expansion.version().to_owned(),
        description: expansion.description().to_owned(),
        persist: expansion.persist(),
        placeholders: expansion.placeholders(),
        owner,
        enabled,
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".to_owned())
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    type FakeFn = Box<dyn Fn(&Context<'_>, &str) -> Option<String> + Send + Sync>;

    /// A test expansion made of a closure.
    struct Fake {
        id: &'static str,
        persist: bool,
        f: FakeFn,
    }

    impl Expansion for Fake {
        fn identifier(&self) -> &str {
            self.id
        }
        fn author(&self) -> &str {
            "test"
        }
        fn version(&self) -> &str {
            "1.0"
        }
        fn persist(&self) -> bool {
            self.persist
        }
        fn placeholders(&self) -> Vec<String> {
            vec![format!("%{}_x%", self.id)]
        }
        fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
            (self.f)(cx, params)
        }
    }

    fn fake(
        id: &'static str,
        f: impl Fn(&Context<'_>, &str) -> Option<String> + Send + Sync + 'static,
    ) -> Arc<dyn Expansion> {
        Arc::new(Fake {
            id,
            persist: true,
            f: Box::new(f),
        })
    }

    fn registry() -> Registry {
        let r = Registry::new(Settings::default(), Snapshot::new());
        r.set_error_log(Arc::new(|_| {}));
        r
    }

    fn uuid(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    #[test]
    fn identifiers_are_validated() {
        for ok in ["player", "a", "a.b-c", "x1", &"a".repeat(64)] {
            assert!(valid_identifier(ok), "{ok}");
        }
        for bad in ["", "Player", "a_b", "a b", "%a", "ä", &"a".repeat(65)] {
            assert!(!valid_identifier(bad), "{bad}");
        }
    }

    #[test]
    fn register_rejects_a_bad_identifier() {
        let r = registry();
        let err = r.register(fake("Bad_Id", |_, _| None), "t").unwrap_err();
        assert!(matches!(err, RegisterError::InvalidIdentifier(_)));
        assert!(err.to_string().contains("Bad_Id"));
        assert!(r.is_empty());
    }

    #[test]
    fn same_owner_replaces_other_owner_is_refused() {
        let r = registry();
        r.register(fake("a", |_, _| Some("1".into())), "one")
            .unwrap();
        r.register(fake("a", |_, _| Some("2".into())), "one")
            .unwrap();
        assert_eq!(r.value("a", "", None).as_deref(), Some("2"));
        let err = r
            .register(fake("a", |_, _| Some("3".into())), "two")
            .unwrap_err();
        assert_eq!(
            err,
            RegisterError::Duplicate {
                identifier: "a".into(),
                owner: "one".into()
            }
        );
        assert_eq!(r.value("a", "", None).as_deref(), Some("2"));
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn unregister_and_get() {
        let r = registry();
        r.register(fake("a", |_, _| Some("1".into())), "t").unwrap();
        assert!(r.get("A").is_some());
        assert!(r.contains("a"));
        assert!(r.unregister("a"));
        assert!(!r.unregister("a"));
        assert!(r.get("a").is_none());
        assert_eq!(r.value("a", "", None), None);
    }

    #[test]
    fn list_is_sorted_with_metadata() {
        let r = registry();
        for id in ["zeta", "alpha", "mid"] {
            r.register(fake(id, |_, _| None), "t").unwrap();
        }
        let ids: Vec<_> = r.list().into_iter().map(|i| i.identifier).collect();
        assert_eq!(ids, ["alpha", "mid", "zeta"]);
        let info = r.info("mid").unwrap();
        assert_eq!(info.owner, "t");
        assert!(info.enabled && info.persist);
        assert_eq!(info.placeholders, ["%mid_x%"]);
        assert_eq!(info.author, "test");
    }

    #[test]
    fn resolves_text_with_params_and_player() {
        let r = registry();
        r.register(
            fake("echo", |cx, p| {
                Some(format!("{p}/{}", cx.player.map_or(0, |u| u.to_u128())))
            }),
            "t",
        )
        .unwrap();
        assert_eq!(
            r.resolve_text(Some(uuid(7)), None, "a %echo_Hi% b"),
            "a Hi/7 b"
        );
        assert_eq!(r.resolve_text(None, None, "%echo%"), "/0");
        assert_eq!(r.resolve_text(None, None, "{echo_x}"), "{echo_x}");
        assert_eq!(r.resolve_brackets(None, None, "{echo_x}"), "x/0");
        assert_eq!(r.resolve_all(None, None, "%echo_a% {echo_b}"), "a/0 b/0");
    }

    #[test]
    fn nested_brackets_resolve_in_params() {
        let r = registry();
        r.register(fake("inner", |_, _| Some("21".into())), "t")
            .unwrap();
        r.register(
            fake("math", |_, p| {
                let (a, b) = p.split_once('*')?;
                Some((a.parse::<i64>().ok()? * b.parse::<i64>().ok()?).to_string())
            }),
            "t",
        )
        .unwrap();
        assert_eq!(r.resolve_text(None, None, "%math_{inner}*2%"), "42");
    }

    #[test]
    fn relational_context_carries_other() {
        let r = registry();
        r.register(
            fake("rel", |cx, _| {
                Some(format!(
                    "{}-{}",
                    cx.player.map_or(0, |u| u.to_u128()),
                    cx.other.map_or(0, |u| u.to_u128())
                ))
            }),
            "t",
        )
        .unwrap();
        assert_eq!(
            r.resolve_text(Some(uuid(1)), Some(uuid(2)), "%rel_x%"),
            "1-2"
        );
    }

    #[test]
    fn unknown_namespaces_ask_the_fallback() {
        let r = registry();
        r.set_fallback(Arc::new(|id, params, _| {
            (id == "ext").then(|| format!("host:{params}"))
        }));
        assert_eq!(
            r.resolve_text(None, None, "%ext_a% %nope_a%"),
            "host:a %nope_a%"
        );
        assert_eq!(r.value("EXT", "z", None).as_deref(), Some("host:z"));
    }

    #[test]
    fn nested_placeholders_can_come_from_the_fallback() {
        let r = registry();
        r.set_fallback(Arc::new(|id, _, _| (id == "perms").then(|| "admin".into())));
        r.register(fake("echo", |_, p| Some(p.to_owned())), "t")
            .unwrap();
        assert_eq!(r.resolve_text(None, None, "%echo_{perms_group}%"), "admin");
    }

    #[test]
    fn registered_namespaces_win_over_the_fallback() {
        let r = registry();
        r.set_fallback(Arc::new(|_, _, _| Some("host".into())));
        r.register(fake("a", |_, _| None), "t").unwrap();
        // A registered expansion that answers None does not fall through to the host.
        assert_eq!(r.value("a", "", None), None);
    }

    #[test]
    fn a_panicking_expansion_answers_nothing_and_logs_once() {
        let r = Registry::new(Settings::default(), Snapshot::new());
        let messages = Arc::new(Mutex::new(Vec::new()));
        let sink = messages.clone();
        r.set_error_log(Arc::new(move |m| sink.lock().unwrap().push(m.to_owned())));
        r.register(fake("boom", |_, _| panic!("kaput")), "t")
            .unwrap();
        r.register(fake("ok", |_, _| Some("fine".into())), "t")
            .unwrap();
        for _ in 0..3 {
            assert_eq!(
                r.resolve_text(None, None, "%boom_x% %ok_x%"),
                "%boom_x% fine"
            );
        }
        let logged = messages.lock().unwrap();
        assert_eq!(logged.len(), 1);
        assert!(logged[0].contains("boom") && logged[0].contains("kaput"));
        assert_eq!(current_depth(), 0);
    }

    #[test]
    fn a_self_referencing_expansion_ends_at_the_depth_limit() {
        let r = registry();
        r.register(
            fake("loop", |cx, _| {
                Some(format!("({})", cx.resolve("%loop_x%")))
            }),
            "t",
        )
        .unwrap();
        let out = r.resolve_text(None, None, "%loop_x%");
        // max_depth 4: depths 0..=4 answer, the placeholder at depth 5 stays as written.
        assert_eq!(out, "(((((%loop_x%)))))");
        assert_eq!(current_depth(), 0);
    }

    #[test]
    fn depth_is_restored_after_a_resolve() {
        let r = registry();
        r.register(fake("a", |cx, _| Some(cx.depth.to_string())), "t")
            .unwrap();
        assert_eq!(r.resolve_text(None, None, "%a%"), "0");
        assert_eq!(current_depth(), 0);
    }

    #[test]
    fn context_depth_is_visible_to_nested_requests() {
        let r = registry();
        r.register(fake("d", |cx, _| Some(cx.depth.to_string())), "t")
            .unwrap();
        r.register(fake("outer", |cx, _| Some(cx.resolve("%d%"))), "t")
            .unwrap();
        assert_eq!(r.resolve_text(None, None, "%outer%"), "1");
    }

    #[test]
    fn host_reentry_continues_the_depth() {
        let r = registry();
        let again = r.clone();
        // The host calls back into the registry from inside a fallback: the depth carries.
        r.set_fallback(Arc::new(move |_, _, p| {
            Some(again.resolve_text(p, None, "%host_x%"))
        }));
        let out = r.resolve_text(None, None, "%host_x%");
        // Ends instead of recursing without bound.
        assert!(out.contains("%host_x%"), "{out}");
        assert_eq!(current_depth(), 0);
    }

    #[test]
    fn host_value_resolves_nested_params() {
        let r = registry();
        r.register(fake("n", |_, _| Some("5".into())), "t").unwrap();
        r.register(fake("echo", |_, p| Some(p.to_owned())), "t")
            .unwrap();
        assert_eq!(r.host_value("echo", "{n}", None).as_deref(), Some("5"));
        assert_eq!(
            r.host_value("echo", "plain", None).as_deref(),
            Some("plain")
        );
    }

    #[test]
    fn disabled_expansions_answer_nothing() {
        let settings = Settings {
            disabled: vec!["off".into()],
            ..Settings::default()
        };
        let r = Registry::new(settings, Snapshot::new());
        r.register(fake("off", |_, _| Some("x".into())), "t")
            .unwrap();
        r.register(fake("on", |_, _| Some("y".into())), "t")
            .unwrap();
        assert_eq!(r.resolve_text(None, None, "%off_a% %on_a%"), "%off_a% y");
        assert!(!r.info("off").unwrap().enabled);
        assert!(r.set_enabled("off", true));
        assert_eq!(r.value("off", "", None).as_deref(), Some("x"));
        assert!(!r.set_enabled("missing", true));
    }

    #[test]
    fn set_settings_reapplies_the_disabled_list() {
        let r = registry();
        r.register(fake("a", |_, _| Some("x".into())), "t").unwrap();
        let s = Settings {
            disabled: vec!["a".into()],
            ..Settings::default()
        };
        r.set_settings(s);
        assert_eq!(r.value("a", "", None), None);
        r.set_settings(Settings::default());
        assert_eq!(r.value("a", "", None).as_deref(), Some("x"));
    }

    #[test]
    fn non_persistent_expansions_are_removed_on_request() {
        let r = registry();
        r.register(fake("keep", |_, _| None), "t").unwrap();
        r.register(
            Arc::new(Fake {
                id: "temp",
                persist: false,
                f: Box::new(|_, _| None),
            }),
            "t",
        )
        .unwrap();
        assert_eq!(r.unregister_non_persistent(), ["temp"]);
        assert!(r.contains("keep") && !r.contains("temp"));
    }

    struct Recorder(Mutex<Vec<String>>);

    impl Bridge for Recorder {
        fn attach(&self, _: &Registry, id: &str) -> bool {
            self.0.lock().unwrap().push(format!("+{id}"));
            true
        }
        fn detach(&self, id: &str) {
            self.0.lock().unwrap().push(format!("-{id}"));
        }
    }

    #[test]
    fn the_bridge_follows_registration() {
        let r = registry();
        let bridge = Arc::new(Recorder(Mutex::default()));
        r.register(fake("early", |_, _| None), "t").unwrap();
        r.set_bridge(bridge.clone());
        r.register(fake("late", |_, _| None), "t").unwrap();
        r.set_enabled("late", false);
        r.set_enabled("late", true);
        r.unregister("early");
        r.clear();
        let log = bridge.0.lock().unwrap().clone();
        assert_eq!(
            log,
            ["+early", "+late", "-late", "+late", "-early", "-late"]
        );
    }

    /// A host model: the set of attached namespaces, with a check that calls never overlap.
    #[derive(Default)]
    struct FakeHost {
        attached: Mutex<BTreeSet<String>>,
        busy: AtomicBool,
        calls: std::sync::atomic::AtomicUsize,
    }

    impl FakeHost {
        fn enter(&self) {
            assert!(
                !self.busy.swap(true, Ordering::SeqCst),
                "two threads talk to the host at once"
            );
            self.calls.fetch_add(1, Ordering::SeqCst);
        }
        fn leave(&self) {
            self.busy.store(false, Ordering::SeqCst);
        }
    }

    impl Bridge for FakeHost {
        fn attach(&self, _: &Registry, id: &str) -> bool {
            self.enter();
            std::thread::yield_now();
            self.attached.lock().unwrap().insert(id.to_owned());
            self.leave();
            true
        }
        fn detach(&self, id: &str) {
            self.enter();
            std::thread::yield_now();
            self.attached.lock().unwrap().remove(id);
            self.leave();
        }
    }

    fn enabled_ids(r: &Registry) -> BTreeSet<String> {
        r.list()
            .into_iter()
            .filter(|i| i.enabled)
            .map(|i| i.identifier)
            .collect()
    }

    #[test]
    fn threads_toggling_one_namespace_leave_the_host_in_step() {
        for round in 0..20 {
            let r = registry();
            let host = Arc::new(FakeHost::default());
            r.set_bridge(host.clone());
            r.register(fake("shared", |_, _| Some("x".into())), "t")
                .unwrap();
            let threads: Vec<_> = (0..6)
                .map(|n| {
                    let r = r.clone();
                    std::thread::spawn(move || {
                        for i in 0..500 {
                            match (n + i) % 4 {
                                0 => {
                                    r.set_enabled("shared", false);
                                }
                                1 => {
                                    r.set_enabled("shared", true);
                                }
                                2 => {
                                    let _ = r.register(fake("shared", |_, _| None), "t");
                                }
                                _ => {
                                    r.unregister("shared");
                                }
                            }
                            // The registry stays usable while others mutate it.
                            let _ = r.value("shared", "", None);
                        }
                    })
                })
                .collect();
            for t in threads {
                t.join().unwrap();
            }
            assert_eq!(
                *host.attached.lock().unwrap(),
                enabled_ids(&r),
                "round {round}"
            );
            // Whatever the last state was, one more full cycle ends in step too.
            r.register(fake("shared", |_, _| None), "t").ok();
            r.set_enabled("shared", true);
            assert!(host.attached.lock().unwrap().contains("shared"));
            r.clear();
            assert!(host.attached.lock().unwrap().is_empty());
        }
    }

    /// A host that refuses while `refuse` is set and counts the attach calls.
    #[derive(Default)]
    struct Refusing {
        refuse: AtomicBool,
        attaches: std::sync::atomic::AtomicUsize,
        attached: Mutex<BTreeSet<String>>,
    }

    impl Bridge for Refusing {
        fn attach(&self, _: &Registry, id: &str) -> bool {
            self.attaches.fetch_add(1, Ordering::SeqCst);
            if self.refuse.load(Ordering::SeqCst) {
                return false;
            }
            self.attached.lock().unwrap().insert(id.to_owned());
            true
        }
        fn detach(&self, id: &str) {
            self.attached.lock().unwrap().remove(id);
        }
    }

    #[test]
    fn a_namespace_the_host_refused_is_not_claimed_and_is_retried_at_the_next_change() {
        let r = registry();
        let host = Arc::new(Refusing::default());
        host.refuse.store(true, Ordering::SeqCst);
        r.set_bridge(host.clone());
        r.register(fake("a", |_, _| None), "t").unwrap();
        // One attempt per change, no retry loop.
        assert_eq!(host.attaches.load(Ordering::SeqCst), 1);
        assert!(r.0.bridged.lock().unwrap().is_empty());
        host.refuse.store(false, Ordering::SeqCst);
        r.register(fake("b", |_, _| None), "t").unwrap();
        assert_eq!(*host.attached.lock().unwrap(), enabled_ids(&r));
        assert_eq!(*r.0.bridged.lock().unwrap(), enabled_ids(&r));
        // Disabling a namespace that was never attached still ends in step.
        host.refuse.store(true, Ordering::SeqCst);
        r.register(fake("c", |_, _| None), "t").unwrap();
        assert!(!r.0.bridged.lock().unwrap().contains("c"));
        r.set_enabled("c", false);
        assert_eq!(*r.0.bridged.lock().unwrap(), enabled_ids(&r));
    }

    #[test]
    fn a_bridge_that_changes_the_registry_on_every_call_ends() {
        struct Churn(std::sync::atomic::AtomicUsize);
        impl Bridge for Churn {
            fn attach(&self, r: &Registry, _: &str) -> bool {
                let n = self.0.fetch_add(1, Ordering::SeqCst);
                let id: &'static str = Box::leak(format!("n{n}").into_boxed_str());
                let _ = r.register(fake(id, |_, _| None), "t");
                true
            }
            fn detach(&self, _: &str) {}
        }
        let r = registry();
        r.set_bridge(Arc::new(Churn(Default::default())));
        r.register(fake("seed", |_, _| None), "t").unwrap();
        assert!(r.len() >= 2);
    }

    #[test]
    fn a_bridge_that_calls_back_into_the_registry_does_not_deadlock() {
        struct Reentrant(Mutex<BTreeSet<String>>);
        impl Bridge for Reentrant {
            fn attach(&self, r: &Registry, id: &str) -> bool {
                self.0.lock().unwrap().insert(id.to_owned());
                if id == "a" {
                    // Registering from inside the host call: handled by the outer call.
                    r.register(fake("b", |_, _| None), "t").unwrap();
                }
                true
            }
            fn detach(&self, id: &str) {
                self.0.lock().unwrap().remove(id);
            }
        }
        let r = registry();
        let host = Arc::new(Reentrant(Mutex::default()));
        r.set_bridge(host.clone());
        r.register(fake("a", |_, _| None), "t").unwrap();
        assert_eq!(*host.0.lock().unwrap(), enabled_ids(&r));
        assert!(r.contains("b"));
        assert_eq!(host.0.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_host_that_waits_for_an_in_flight_provider_does_not_deadlock() {
        use std::sync::OnceLock;

        // The host's detach waits for a provider running on another thread, as a real host
        // waiting for in-flight providers would; the provider changes the registry.
        #[derive(Default)]
        struct Waiting {
            attached: Mutex<BTreeSet<String>>,
            registry: OnceLock<Registry>,
        }
        impl Bridge for Waiting {
            fn attach(&self, r: &Registry, id: &str) -> bool {
                let _ = self.registry.set(r.clone());
                self.attached.lock().unwrap().insert(id.to_owned());
                true
            }
            fn detach(&self, id: &str) {
                self.attached.lock().unwrap().remove(id);
                if id == "x" {
                    let r = self.registry.get().unwrap().clone();
                    let provider = std::thread::spawn(move || r.value("p", "", None));
                    // join() would hang forever if the provider blocked on the bridge lock.
                    assert_eq!(provider.join().unwrap().as_deref(), Some("ok"));
                }
            }
        }
        let r = registry();
        let host = Arc::new(Waiting::default());
        r.set_bridge(host.clone());
        let inner = r.clone();
        r.register(
            fake("p", move |_, _| {
                inner.register(fake("q", |_, _| None), "t").unwrap();
                inner.set_enabled("q", false);
                inner.set_enabled("q", true);
                Some("ok".into())
            }),
            "t",
        )
        .unwrap();
        r.register(fake("x", |_, _| None), "t").unwrap();
        assert!(r.unregister("x"));
        assert!(r.contains("q") && !r.contains("x"));
        assert_eq!(*host.attached.lock().unwrap(), enabled_ids(&r));
    }

    #[test]
    fn a_low_max_depth_stops_chained_expansions() {
        let mut s = Settings::default();
        s.general.max_depth = 1;
        let r = Registry::new(s, Snapshot::new());
        r.register(fake("a", |cx, _| Some(cx.resolve("%b%"))), "t")
            .unwrap();
        r.register(fake("b", |cx, _| Some(cx.resolve("%c%"))), "t")
            .unwrap();
        r.register(fake("c", |_, _| Some("C".into())), "t").unwrap();
        // a (depth 0) -> b (depth 1) -> c would be depth 2: refused, stays as written.
        assert_eq!(r.resolve_text(None, None, "%a%"), "%c%");
    }

    #[test]
    fn finish_translates_colors_when_enabled() {
        let r = registry();
        assert_eq!(r.finish("&aHi"), "§aHi");
        let mut s = Settings::default();
        s.format.translate_colors = false;
        r.set_settings(s);
        assert_eq!(r.finish("&aHi"), "&aHi");
    }

    #[test]
    fn context_helpers() {
        let r = registry();
        r.register(
            fake("h", |cx, p| match p {
                "bool" => Some(cx.bool_text(true)),
                "snap" => Some(cx.snapshot().player_count().to_string()),
                "dec" => Some(cx.settings().format.number_decimals.to_string()),
                "val" => cx.value("h", "bool"),
                _ => None,
            }),
            "t",
        )
        .unwrap();
        assert_eq!(r.value("h", "bool", None).as_deref(), Some("yes"));
        assert_eq!(r.value("h", "snap", None).as_deref(), Some("0"));
        assert_eq!(r.value("h", "dec", None).as_deref(), Some("2"));
        assert_eq!(r.value("h", "val", None).as_deref(), Some("yes"));
    }

    #[test]
    fn cap_on_output_applies_to_resolved_text() {
        let mut s = Settings::default();
        s.general.max_output_chars = 256;
        let r = Registry::new(s, Snapshot::new());
        r.register(fake("big", |_, _| Some("x".repeat(1000))), "t")
            .unwrap();
        assert_eq!(r.resolve_text(None, None, "%big_a%%big_b%").len(), 256);
    }
}
