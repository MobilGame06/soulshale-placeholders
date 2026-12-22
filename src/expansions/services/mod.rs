//! The `services` group: `groups`, `economy`, `vault` and `service` over the host contracts.
//!
//! Everything here is optional. The server may have a groups provider (for example
//! `soulshale-perms`), an economy provider, both or neither. Each expansion is always
//! registered, so it shows up in `/papi list`, but it answers `None` (the text stays as
//! written) while nobody provides what it needs, and also when a provider call fails.
//!
//! The calls to the host sit behind the small traits [`GroupsSource`], [`EconomySource`] and
//! [`ProvidersSource`]; the real implementations call `soulshale_plugin::services`, the tests
//! use fakes. No provider is ever asked about a player who is not online (not in the
//! snapshot), because provider calls may block.

use std::sync::Arc;

use soulshale_plugin::Uuid;
use soulshale_plugin::services::{self, Contract, ProviderInfo};

use crate::engine::{Context, Expansion};
use crate::settings::Settings;
use crate::snapshot::Snapshot;

mod economy;
mod groups;
mod providers;
mod vault;

/// A provider call that did not produce an answer: no provider, or the call failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Unavailable;

type Reply<T> = Result<T, Unavailable>;

/// Whose value is asked.
#[derive(Clone, Copy, Debug)]
enum Holder<'a> {
    Player(Uuid),
    Group(&'a str),
}

/// Which value is asked.
#[derive(Clone, Copy, Debug)]
enum Value<'a> {
    Primary,
    Prefix,
    Suffix,
    Meta(&'a str),
}

/// What the expansions need from the groups contract.
trait GroupsSource: Send + Sync + 'static {
    /// The groups of a player, the primary one first.
    fn of(&self, player: Uuid) -> Reply<Vec<String>>;
    /// Every group.
    fn all(&self) -> Reply<Vec<String>>;
    /// A value; `Ok(None)` when the holder has none.
    fn value(&self, holder: Holder<'_>, value: Value<'_>) -> Reply<Option<String>>;
}

/// What the expansions need from the economy contract.
trait EconomySource: Send + Sync + 'static {
    /// Digits after the decimal point; negative: any.
    fn fractional_digits(&self) -> Reply<i32>;
    /// The name of one or several units of a currency (empty: the default one).
    fn currency_name(&self, currency: &str, plural: bool) -> Reply<String>;
    /// An amount formatted by the provider.
    fn format(&self, currency: &str, amount: f64) -> Reply<String>;
    /// Whether the account exists.
    fn has_account(&self, account: Uuid) -> Reply<bool>;
    /// The balance of an account.
    fn balance(&self, account: Uuid, currency: &str) -> Reply<f64>;
    /// The economy's name.
    fn name(&self) -> Reply<String>;
}

/// What the `service` expansion needs from the provider listing.
trait ProvidersSource: Send + Sync + 'static {
    fn providers(&self, of: Contract) -> Reply<Vec<ProviderInfo>>;
}

struct HostGroups;

impl GroupsSource for HostGroups {
    fn of(&self, player: Uuid) -> Reply<Vec<String>> {
        services::Groups::of(player, "").map_err(|_| Unavailable)
    }

    fn all(&self) -> Reply<Vec<String>> {
        services::Groups::all().map_err(|_| Unavailable)
    }

    fn value(&self, holder: Holder<'_>, value: Value<'_>) -> Reply<Option<String>> {
        let holder = match holder {
            Holder::Player(uuid) => services::Holder::Player(uuid),
            Holder::Group(name) => services::Holder::Group(name),
        };
        let value = match value {
            Value::Primary => services::GroupValue::PrimaryGroup,
            Value::Prefix => services::GroupValue::Prefix,
            Value::Suffix => services::GroupValue::Suffix,
            Value::Meta(key) => services::GroupValue::Meta(key),
        };
        services::Groups::value(holder, "", value).map_err(|_| Unavailable)
    }
}

struct HostEconomy;

impl EconomySource for HostEconomy {
    fn fractional_digits(&self) -> Reply<i32> {
        services::Economy::fractional_digits().map_err(|_| Unavailable)
    }

    fn currency_name(&self, currency: &str, plural: bool) -> Reply<String> {
        services::Economy::currency_name(currency, plural).map_err(|_| Unavailable)
    }

    fn format(&self, currency: &str, amount: f64) -> Reply<String> {
        services::Economy::format(currency, amount).map_err(|_| Unavailable)
    }

    fn has_account(&self, account: Uuid) -> Reply<bool> {
        services::Economy::has_account(account).map_err(|_| Unavailable)
    }

    fn balance(&self, account: Uuid, currency: &str) -> Reply<f64> {
        services::Economy::balance(account, currency).map_err(|_| Unavailable)
    }

    fn name(&self) -> Reply<String> {
        services::Economy::name().map_err(|_| Unavailable)
    }
}

struct HostProviders;

impl ProvidersSource for HostProviders {
    fn providers(&self, of: Contract) -> Reply<Vec<ProviderInfo>> {
        services::providers(of).map_err(|_| Unavailable)
    }
}

/// The online player a request is for: `None` for console text and for players the snapshot
/// does not know, so no provider is asked about them.
fn online_player(cx: &Context<'_>) -> Option<Uuid> {
    let uuid = cx.player?;
    cx.snapshot().player(uuid).map(|_| uuid)
}

/// The rest of `params` after `prefix` (ASCII case-insensitive), `None` when it does not
/// start with it. The rest keeps its case.
fn after<'a>(params: &'a str, prefix: &str) -> Option<&'a str> {
    let head = params.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &params[prefix.len()..])
}

/// Whether two names are the same ignoring case (Unicode aware).
fn same_name(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

/// The expansions of this group.
pub fn all(_settings: &Settings, _snapshot: &Snapshot) -> Vec<Arc<dyn Expansion>> {
    let groups: Arc<dyn GroupsSource> = Arc::new(HostGroups);
    let economy: Arc<dyn EconomySource> = Arc::new(HostEconomy);
    vec![
        Arc::new(groups::GroupsExpansion::new(groups.clone())),
        Arc::new(economy::EconomyExpansion::new(economy.clone())),
        Arc::new(vault::VaultExpansion::new(groups, economy)),
        Arc::new(providers::ServiceExpansion::new(
            Arc::new(HostProviders),
            Arc::new(HostEconomy),
        )),
    ]
}

#[cfg(test)]
mod edge;

#[cfg(test)]
mod fakes;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_registers_the_four_expansions_without_a_host() {
        let list = all(&Settings::default(), &Snapshot::new());
        let ids: Vec<_> = list.iter().map(|e| e.identifier().to_owned()).collect();
        assert_eq!(ids, ["groups", "economy", "vault", "service"]);
        for e in &list {
            assert!(!e.placeholders().is_empty());
            assert!(e.persist());
            assert!(crate::engine::valid_identifier(e.identifier()));
        }
    }

    #[test]
    fn after_is_case_insensitive_and_char_safe() {
        assert_eq!(after("META_Some_Key", "meta_"), Some("Some_Key"));
        assert_eq!(after("meta_", "meta_"), Some(""));
        assert_eq!(after("met", "meta_"), None);
        assert_eq!(after("äää", "meta_"), None);
        assert_eq!(after("x", "meta_"), None);
    }

    #[test]
    fn same_name_ignores_case_including_unicode() {
        assert!(same_name("Admin", "aDMIN"));
        assert!(same_name("Ärzte", "ärzte"));
        assert!(!same_name("a", "b"));
    }
}
