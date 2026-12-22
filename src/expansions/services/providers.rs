//! `%service_...%`: which plugins provide the host's contracts. A diagnostics expansion; it
//! needs no player and answers without any provider (an empty text, a count of 0, `false`).
//!
//! `<contract>` is `groups`, `economy`, `protection` or `placeholder`.
//!
//! * `%service_<contract>_provider%`: the plugin id of the provider that answers first, or
//!   empty;
//! * `%service_<contract>_providers%`: the plugin ids of all providers, joined with `, `;
//! * `%service_<contract>_providers_count%`, `%service_<contract>_available%`;
//! * `%service_placeholder_providers%`: the namespaces other plugins registered (`perms`,
//!   `luckperms`, ...), joined with `, `, each listed once;
//! * `%service_economy_name%`: the name the economy gives itself.
//!
//! The listing call can fail; then the placeholder answers nothing.

use std::sync::Arc;

use soulshale_plugin::services::{Contract, ProviderInfo};

use super::{EconomySource, ProvidersSource, Reply, Unavailable};
use crate::engine::{Context, Expansion};

const CONTRACTS: [(&str, Contract); 4] = [
    ("placeholder", Contract::Placeholders),
    ("groups", Contract::Groups),
    ("economy", Contract::Economy),
    ("protection", Contract::Protection),
];

/// The expansion `service`.
pub(super) struct ServiceExpansion {
    src: Arc<dyn ProvidersSource>,
    economy: Arc<dyn EconomySource>,
}

impl ServiceExpansion {
    pub(super) fn new(src: Arc<dyn ProvidersSource>, economy: Arc<dyn EconomySource>) -> Self {
        Self { src, economy }
    }

    fn list(&self, of: Contract) -> Reply<Vec<ProviderInfo>> {
        self.src.providers(of)
    }

    fn answer(&self, cx: &Context<'_>, params: &str) -> Reply<String> {
        let lower = params.to_ascii_lowercase();
        if lower == "economy_name" {
            return self.economy.name();
        }
        let (name, rest) = lower.split_once('_').ok_or(Unavailable)?;
        let contract = CONTRACTS
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, c)| *c)
            .ok_or(Unavailable)?;
        match rest {
            "provider" => Ok(self
                .list(contract)?
                .first()
                .map(|p| p.plugin.clone())
                .unwrap_or_default()),
            "providers" if contract == Contract::Placeholders => {
                let mut names: Vec<String> = Vec::new();
                for info in self.list(contract)? {
                    if !info.name.is_empty() && !names.contains(&info.name) {
                        names.push(info.name);
                    }
                }
                Ok(names.join(", "))
            }
            "providers" => Ok(self
                .list(contract)?
                .into_iter()
                .map(|p| p.plugin)
                .collect::<Vec<_>>()
                .join(", ")),
            "providers_count" => Ok(self.list(contract)?.len().to_string()),
            "available" => Ok(cx.bool_text(!self.list(contract)?.is_empty())),
            _ => Err(Unavailable),
        }
    }
}

impl Expansion for ServiceExpansion {
    fn identifier(&self) -> &str {
        "service"
    }

    fn author(&self) -> &str {
        "Soulshale"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Which plugins provide groups, economy, protection and placeholders (diagnostics)"
    }

    fn placeholders(&self) -> Vec<String> {
        let mut out = vec!["%service_placeholder_providers%".to_owned()];
        for (name, _) in CONTRACTS {
            out.push(format!("%service_{name}_provider%"));
            if name != "placeholder" {
                out.push(format!("%service_{name}_providers%"));
            }
            out.push(format!("%service_{name}_providers_count%"));
            out.push(format!("%service_{name}_available%"));
        }
        out.push("%service_economy_name%".to_owned());
        out
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        self.answer(cx, params).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeEconomy, FakeProviders, service_registry};
    use super::*;

    fn p(fake: &Arc<FakeProviders>, params: &str) -> Option<String> {
        let registry = service_registry(fake.clone(), FakeEconomy::new());
        registry.value("service", params, None)
    }

    #[test]
    fn lists_providers_in_answer_order() {
        let f = FakeProviders::new();
        f.set(Contract::Groups, &[("soulshale-perms", "")]);
        f.set(Contract::Economy, &[("eco-a", ""), ("eco-b", "")]);
        assert_eq!(p(&f, "groups_provider").as_deref(), Some("soulshale-perms"));
        assert_eq!(p(&f, "economy_provider").as_deref(), Some("eco-a"));
        assert_eq!(p(&f, "economy_providers").as_deref(), Some("eco-a, eco-b"));
        assert_eq!(p(&f, "economy_providers_count").as_deref(), Some("2"));
        assert_eq!(p(&f, "groups_available").as_deref(), Some("yes"));
        assert_eq!(p(&f, "ECONOMY_PROVIDER").as_deref(), Some("eco-a"));
    }

    #[test]
    fn no_provider_is_empty_zero_false() {
        let f = FakeProviders::new();
        assert_eq!(p(&f, "groups_provider").as_deref(), Some(""));
        assert_eq!(p(&f, "economy_providers").as_deref(), Some(""));
        assert_eq!(p(&f, "protection_providers_count").as_deref(), Some("0"));
        assert_eq!(p(&f, "economy_available").as_deref(), Some("no"));
        assert_eq!(p(&f, "placeholder_providers").as_deref(), Some(""));
    }

    #[test]
    fn placeholder_providers_are_listed_by_namespace_once() {
        let f = FakeProviders::new();
        f.set(
            Contract::Placeholders,
            &[
                ("soulshale-perms", "perms"),
                ("soulshale-perms", "luckperms"),
                ("other", "perms"),
                ("odd", ""),
            ],
        );
        assert_eq!(
            p(&f, "placeholder_providers").as_deref(),
            Some("perms, luckperms")
        );
        assert_eq!(p(&f, "placeholder_providers_count").as_deref(), Some("4"));
        assert_eq!(
            p(&f, "placeholder_provider").as_deref(),
            Some("soulshale-perms")
        );
    }

    #[test]
    fn a_failing_listing_answers_nothing() {
        let f = FakeProviders::new();
        f.fail(true);
        for params in [
            "groups_provider",
            "economy_providers",
            "placeholder_providers",
            "groups_available",
            "economy_providers_count",
        ] {
            assert_eq!(p(&f, params), None, "{params}");
        }
    }

    #[test]
    fn unknown_names_stay() {
        let f = FakeProviders::new();
        for params in [
            "",
            "groups",
            "groups_",
            "nothing_provider",
            "groups_other",
            "x",
        ] {
            assert_eq!(p(&f, params), None, "{params}");
        }
    }

    #[test]
    fn economy_name_follows_the_economy() {
        let f = FakeProviders::new();
        assert_eq!(p(&f, "economy_name").as_deref(), Some("FakeEco"));
        let registry = service_registry(f, FakeEconomy::unavailable());
        assert_eq!(registry.value("service", "economy_name", None), None);
    }
}
