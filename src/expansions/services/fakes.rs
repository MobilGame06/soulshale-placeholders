//! Fake host contracts for the tests of this group.

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use std::sync::Arc;

use soulshale_plugin::Uuid;
use soulshale_plugin::services::{Contract, ProviderInfo, ServicePriority};

use super::economy::EconomyExpansion;
use super::groups::GroupsExpansion;
use super::providers::ServiceExpansion;
use super::vault::VaultExpansion;
use super::{EconomySource, GroupsSource, Holder, ProvidersSource, Reply, Unavailable, Value};
use crate::engine::{Registry, format};
use crate::settings::Settings;
use crate::snapshot::{PlayerData, Snapshot};

/// The one online player of the test registries.
pub(super) const ONLINE: u128 = 1;

fn registry() -> (Registry, Uuid) {
    let snapshot = Snapshot::new();
    let uuid = Uuid::from_u128(ONLINE);
    snapshot.upsert_player(PlayerData::new(uuid, "Steve", 0));
    let registry = Registry::new(Settings::default(), snapshot);
    registry.set_error_log(Arc::new(|_| {}));
    (registry, uuid)
}

pub(super) fn groups_registry(fake: Arc<FakeGroups>) -> (Registry, Uuid) {
    let (registry, uuid) = registry();
    registry
        .register(Arc::new(GroupsExpansion::new(fake)), "test")
        .expect("registers");
    (registry, uuid)
}

pub(super) fn economy_registry(fake: Arc<FakeEconomy>) -> (Registry, Uuid) {
    let (registry, uuid) = registry();
    registry
        .register(Arc::new(EconomyExpansion::new(fake)), "test")
        .expect("registers");
    (registry, uuid)
}

pub(super) fn vault_registry(
    groups: Arc<FakeGroups>,
    economy: Arc<FakeEconomy>,
) -> (Registry, Uuid) {
    let (registry, uuid) = registry();
    registry
        .register(Arc::new(VaultExpansion::new(groups, economy)), "test")
        .expect("registers");
    (registry, uuid)
}

pub(super) fn service_registry(
    providers: Arc<FakeProviders>,
    economy: Arc<FakeEconomy>,
) -> Registry {
    let (registry, _) = registry();
    registry
        .register(Arc::new(ServiceExpansion::new(providers, economy)), "test")
        .expect("registers");
    registry
}

#[derive(Default)]
struct GroupsData {
    groups: Vec<String>,
    all: Vec<String>,
    values: HashMap<String, String>,
}

/// A groups provider answering from memory.
pub(super) struct FakeGroups {
    data: Mutex<GroupsData>,
    available: AtomicBool,
    fail_values: AtomicBool,
    fail_lists: AtomicBool,
    calls: AtomicUsize,
}

impl FakeGroups {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            data: Mutex::default(),
            available: AtomicBool::new(true),
            fail_values: AtomicBool::new(false),
            fail_lists: AtomicBool::new(false),
            calls: AtomicUsize::new(0),
        })
    }

    pub(super) fn unavailable() -> Arc<Self> {
        let fake = Self::new();
        fake.available.store(false, Ordering::SeqCst);
        fake
    }

    fn data(&self) -> std::sync::MutexGuard<'_, GroupsData> {
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn set_groups(&self, names: &[&str]) {
        self.data().groups = names.iter().map(|s| (*s).to_owned()).collect();
    }

    pub(super) fn set_all(&self, names: &[&str]) {
        self.data().all = names.iter().map(|s| (*s).to_owned()).collect();
    }

    /// `kind` is `primary`, `prefix`, `suffix` or `meta:<key>`.
    pub(super) fn set_player_value(&self, kind: &str, value: &str) {
        self.data()
            .values
            .insert(format!("p:{kind}"), value.to_owned());
    }

    pub(super) fn set_group_value(&self, group: &str, kind: &str, value: &str) {
        self.data()
            .values
            .insert(format!("g:{group}:{kind}"), value.to_owned());
    }

    pub(super) fn fail_values(&self, on: bool) {
        self.fail_values.store(on, Ordering::SeqCst);
    }

    pub(super) fn fail_lists(&self, on: bool) {
        self.fail_lists.store(on, Ordering::SeqCst);
    }

    pub(super) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn enter(&self, failing: &AtomicBool) -> Reply<()> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.available.load(Ordering::SeqCst) && !failing.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(Unavailable)
        }
    }
}

impl GroupsSource for FakeGroups {
    fn of(&self, _player: Uuid) -> Reply<Vec<String>> {
        self.enter(&self.fail_lists)?;
        Ok(self.data().groups.clone())
    }

    fn all(&self) -> Reply<Vec<String>> {
        self.enter(&self.fail_lists)?;
        Ok(self.data().all.clone())
    }

    fn value(&self, holder: Holder<'_>, value: Value<'_>) -> Reply<Option<String>> {
        self.enter(&self.fail_values)?;
        let kind = match value {
            Value::Primary => "primary".to_owned(),
            Value::Prefix => "prefix".to_owned(),
            Value::Suffix => "suffix".to_owned(),
            Value::Meta(key) => format!("meta:{key}"),
        };
        let key = match holder {
            Holder::Player(_) => format!("p:{kind}"),
            Holder::Group(name) => format!("g:{name}:{kind}"),
        };
        Ok(self.data().values.get(&key).cloned())
    }
}

struct EconomyData {
    balances: HashMap<String, f64>,
    digits: i32,
    has_account: bool,
}

/// An economy provider answering from memory; the default currency is `""`.
pub(super) struct FakeEconomy {
    data: Mutex<EconomyData>,
    available: AtomicBool,
    fail_format: AtomicBool,
    fail_balance: AtomicBool,
    calls: AtomicUsize,
}

impl FakeEconomy {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            data: Mutex::new(EconomyData {
                balances: HashMap::new(),
                digits: 2,
                has_account: true,
            }),
            available: AtomicBool::new(true),
            fail_format: AtomicBool::new(false),
            fail_balance: AtomicBool::new(false),
            calls: AtomicUsize::new(0),
        })
    }

    pub(super) fn unavailable() -> Arc<Self> {
        let fake = Self::new();
        fake.available.store(false, Ordering::SeqCst);
        fake
    }

    fn data(&self) -> std::sync::MutexGuard<'_, EconomyData> {
        self.data.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn set_balance(&self, currency: &str, value: f64) {
        self.data().balances.insert(currency.to_owned(), value);
    }

    pub(super) fn set_digits(&self, digits: i32) {
        self.data().digits = digits;
    }

    pub(super) fn set_has_account(&self, yes: bool) {
        self.data().has_account = yes;
    }

    pub(super) fn fail_format(&self, on: bool) {
        self.fail_format.store(on, Ordering::SeqCst);
    }

    pub(super) fn fail_balance(&self, on: bool) {
        self.fail_balance.store(on, Ordering::SeqCst);
    }

    pub(super) fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn enter(&self) -> Reply<()> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.available.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(Unavailable)
        }
    }
}

impl EconomySource for FakeEconomy {
    fn fractional_digits(&self) -> Reply<i32> {
        self.enter()?;
        Ok(self.data().digits)
    }

    fn currency_name(&self, currency: &str, plural: bool) -> Reply<String> {
        self.enter()?;
        Ok(match (currency.is_empty(), plural) {
            (true, false) => "Dollar".to_owned(),
            (true, true) => "Dollars".to_owned(),
            (false, false) => format!("{currency}-one"),
            (false, true) => format!("{currency}-many"),
        })
    }

    fn format(&self, _currency: &str, amount: f64) -> Reply<String> {
        self.enter()?;
        if self.fail_format.load(Ordering::SeqCst) {
            return Err(Unavailable);
        }
        Ok(format!(
            "${}",
            format::trim_zeros(&format::number(amount, 2, false))
        ))
    }

    fn has_account(&self, _account: Uuid) -> Reply<bool> {
        self.enter()?;
        Ok(self.data().has_account)
    }

    fn balance(&self, _account: Uuid, currency: &str) -> Reply<f64> {
        self.enter()?;
        if self.fail_balance.load(Ordering::SeqCst) {
            return Err(Unavailable);
        }
        self.data()
            .balances
            .get(currency)
            .copied()
            .ok_or(Unavailable)
    }

    fn name(&self) -> Reply<String> {
        self.enter()?;
        Ok("FakeEco".to_owned())
    }
}

/// A provider listing answering from memory.
pub(super) struct FakeProviders {
    lists: Mutex<HashMap<&'static str, Vec<ProviderInfo>>>,
    failing: AtomicBool,
}

fn contract_key(of: Contract) -> &'static str {
    match of {
        Contract::Placeholders => "placeholders",
        Contract::Economy => "economy",
        Contract::Groups => "groups",
        Contract::Protection => "protection",
    }
}

impl FakeProviders {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            lists: Mutex::default(),
            failing: AtomicBool::new(false),
        })
    }

    /// `(plugin id, namespace)` pairs, the first answers first.
    pub(super) fn set(&self, of: Contract, providers: &[(&str, &str)]) {
        let list = providers
            .iter()
            .map(|(plugin, name)| ProviderInfo {
                plugin: (*plugin).to_owned(),
                priority: ServicePriority::Normal,
                name: (*name).to_owned(),
            })
            .collect();
        self.lists
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(contract_key(of), list);
    }

    pub(super) fn fail(&self, on: bool) {
        self.failing.store(on, Ordering::SeqCst);
    }
}

impl ProvidersSource for FakeProviders {
    fn providers(&self, of: Contract) -> Reply<Vec<ProviderInfo>> {
        if self.failing.load(Ordering::SeqCst) {
            return Err(Unavailable);
        }
        let lists = self.lists.lock().unwrap_or_else(|e| e.into_inner());
        Ok(lists.get(contract_key(of)).cloned().unwrap_or_default())
    }
}
