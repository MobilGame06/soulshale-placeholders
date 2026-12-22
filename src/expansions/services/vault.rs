//! `%vault_...%`: the names of PlaceholderAPI's Vault expansion, answered from the host's
//! groups and economy contracts, so texts written for Paper keep working.
//!
//! Answered: `eco_balance`, `eco_balance_fixed`, `eco_balance_formatted`,
//! `eco_balance_commas`, `prefix`, `suffix`, `group`, `rank`, `groups`, `groupprefix`,
//! `groupsuffix`, `rankprefix`, `ranksuffix`, `hasgroup_<group>`, `inprimarygroup_<group>`.
//!
//! Not answered (the text stays): `has_<permission>`. Checking a permission needs a player
//! handle and the SDK states no thread rule for it, so it is not called from placeholders;
//! use the permissions plugin's own namespace for that.
//!
//! Notes on values: as in Vault, `eco_balance` has no decimals (the amount is cut, not
//! rounded) and `eco_balance_fixed` is the amount rounded to whole units.

use std::sync::Arc;

use super::economy;
use super::groups::{self, DEFAULT_SEPARATOR};
use super::{EconomySource, GroupsSource, Holder, Reply, Unavailable, Value, after, online_player};
use crate::engine::{Context, Expansion, format};

/// The expansion `vault`.
pub(super) struct VaultExpansion {
    groups: Arc<dyn GroupsSource>,
    economy: Arc<dyn EconomySource>,
}

impl VaultExpansion {
    pub(super) fn new(groups: Arc<dyn GroupsSource>, economy: Arc<dyn EconomySource>) -> Self {
        Self { groups, economy }
    }

    fn answer(&self, cx: &Context<'_>, params: &str) -> Reply<String> {
        let g = self.groups.as_ref();
        let lower = params.to_ascii_lowercase();
        let player = || online_player(cx).ok_or(Unavailable);
        match lower.as_str() {
            "eco_balance" => {
                let value = economy::balance(self.economy.as_ref(), player()?, "")?;
                return Ok(format::number(value.trunc(), 0, false));
            }
            "eco_balance_fixed" => {
                let value = economy::balance(self.economy.as_ref(), player()?, "")?;
                return Ok(format::number(value, 0, false));
            }
            "eco_balance_commas" => {
                let value = economy::balance(self.economy.as_ref(), player()?, "")?;
                return Ok(format::number(value.trunc(), 0, true));
            }
            "eco_balance_formatted" => {
                let value = economy::balance(self.economy.as_ref(), player()?, "")?;
                return economy::formatted(self.economy.as_ref(), "", value);
            }
            "prefix" => return groups::text(g, Holder::Player(player()?), Value::Prefix),
            "suffix" => return groups::text(g, Holder::Player(player()?), Value::Suffix),
            "group" | "rank" => return groups::primary(g, player()?),
            "groups" => return Ok(groups::groups_of(g, player()?)?.join(DEFAULT_SEPARATOR)),
            "groupprefix" | "rankprefix" => {
                return self.primary_decoration(player()?, Value::Prefix);
            }
            "groupsuffix" | "ranksuffix" => {
                return self.primary_decoration(player()?, Value::Suffix);
            }
            _ => {}
        }
        if let Some(group) = after(params, "hasgroup_") {
            if group.is_empty() {
                return Err(Unavailable);
            }
            return Ok(cx.bool_text(groups::is_in(g, player()?, group)?));
        }
        if let Some(group) = after(params, "inprimarygroup_") {
            if group.is_empty() {
                return Err(Unavailable);
            }
            return Ok(cx.bool_text(groups::is_primary(g, player()?, group)?));
        }
        Err(Unavailable)
    }

    /// The prefix or suffix of the player's primary group.
    fn primary_decoration(
        &self,
        player: soulshale_plugin::Uuid,
        value: Value<'_>,
    ) -> Reply<String> {
        let g = self.groups.as_ref();
        let primary = groups::primary(g, player)?;
        if primary.is_empty() {
            return Ok(String::new());
        }
        groups::group_decoration(g, &primary, value)
    }
}

impl Expansion for VaultExpansion {
    fn identifier(&self) -> &str {
        "vault"
    }

    fn author(&self) -> &str {
        "Soulshale"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "PlaceholderAPI's Vault names over the groups and economy providers (optional)"
    }

    fn placeholders(&self) -> Vec<String> {
        [
            "eco_balance",
            "eco_balance_fixed",
            "eco_balance_formatted",
            "eco_balance_commas",
            "prefix",
            "suffix",
            "group",
            "rank",
            "groups",
            "groupprefix",
            "groupsuffix",
            "rankprefix",
            "ranksuffix",
            "hasgroup_<group>",
            "inprimarygroup_<group>",
        ]
        .iter()
        .map(|p| format!("%vault_{p}%"))
        .collect()
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        self.answer(cx, params).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeEconomy, FakeGroups, vault_registry};
    use super::*;

    fn fixture() -> (Arc<FakeGroups>, Arc<FakeEconomy>) {
        let g = FakeGroups::new();
        g.set_groups(&["Admin", "Default"]);
        g.set_all(&["Admin", "Default"]);
        g.set_player_value("primary", "Admin");
        g.set_player_value("prefix", "&c[A] ");
        g.set_player_value("suffix", "~");
        g.set_group_value("Admin", "prefix", "&4A");
        g.set_group_value("Admin", "suffix", "a");
        let e = FakeEconomy::new();
        e.set_balance("", 1234.99);
        (g, e)
    }

    fn p(g: &Arc<FakeGroups>, e: &Arc<FakeEconomy>, params: &str) -> Option<String> {
        let (registry, player) = vault_registry(g.clone(), e.clone());
        registry.value("vault", params, Some(player))
    }

    #[test]
    fn economy_names() {
        let (g, e) = fixture();
        assert_eq!(p(&g, &e, "eco_balance").as_deref(), Some("1234"));
        assert_eq!(p(&g, &e, "eco_balance_fixed").as_deref(), Some("1235"));
        assert_eq!(p(&g, &e, "eco_balance_commas").as_deref(), Some("1,234"));
        assert_eq!(
            p(&g, &e, "eco_balance_formatted").as_deref(),
            Some("$1234.99")
        );
        e.set_balance("", -5.5);
        assert_eq!(p(&g, &e, "eco_balance").as_deref(), Some("-5"));
        e.set_balance("", f64::NAN);
        assert_eq!(p(&g, &e, "eco_balance"), None);
    }

    #[test]
    fn group_names() {
        let (g, e) = fixture();
        assert_eq!(p(&g, &e, "prefix").as_deref(), Some("&c[A] "));
        assert_eq!(p(&g, &e, "suffix").as_deref(), Some("~"));
        assert_eq!(p(&g, &e, "group").as_deref(), Some("Admin"));
        assert_eq!(p(&g, &e, "rank").as_deref(), Some("Admin"));
        assert_eq!(p(&g, &e, "groups").as_deref(), Some("Admin, Default"));
        assert_eq!(p(&g, &e, "groupprefix").as_deref(), Some("&4A"));
        assert_eq!(p(&g, &e, "rankprefix").as_deref(), Some("&4A"));
        assert_eq!(p(&g, &e, "groupsuffix").as_deref(), Some("a"));
        assert_eq!(p(&g, &e, "ranksuffix").as_deref(), Some("a"));
        assert_eq!(p(&g, &e, "hasgroup_default").as_deref(), Some("yes"));
        assert_eq!(p(&g, &e, "hasgroup_vip").as_deref(), Some("no"));
        assert_eq!(p(&g, &e, "inprimarygroup_ADMIN").as_deref(), Some("yes"));
        assert_eq!(p(&g, &e, "inprimarygroup_default").as_deref(), Some("no"));
    }

    #[test]
    fn a_player_without_a_primary_group_has_empty_decorations() {
        let (g, e) = fixture();
        g.set_player_value("primary", "");
        assert_eq!(p(&g, &e, "groupprefix").as_deref(), Some(""));
        assert_eq!(p(&g, &e, "inprimarygroup_"), None);
        assert_eq!(p(&g, &e, "inprimarygroup_admin").as_deref(), Some("no"));
    }

    #[test]
    fn has_permission_is_not_answered() {
        let (g, e) = fixture();
        assert_eq!(p(&g, &e, "has_essentials.fly"), None);
        assert_eq!(p(&g, &e, "has_"), None);
        assert_eq!(p(&g, &e, "hasgroup_"), None);
        assert_eq!(p(&g, &e, "unknown"), None);
    }

    #[test]
    fn without_providers_everything_stays() {
        let g = FakeGroups::unavailable();
        let e = FakeEconomy::unavailable();
        for params in [
            "eco_balance",
            "eco_balance_fixed",
            "eco_balance_formatted",
            "eco_balance_commas",
            "prefix",
            "suffix",
            "group",
            "rank",
            "groups",
            "groupprefix",
            "rankprefix",
            "hasgroup_a",
            "inprimarygroup_a",
        ] {
            assert_eq!(p(&g, &e, params), None, "{params}");
        }
    }

    #[test]
    fn only_the_economy_may_be_missing() {
        let (g, _) = fixture();
        let e = FakeEconomy::unavailable();
        assert_eq!(p(&g, &e, "group").as_deref(), Some("Admin"));
        assert_eq!(p(&g, &e, "eco_balance"), None);
    }

    #[test]
    fn missing_players_are_never_asked() {
        let (g, e) = fixture();
        let (registry, _online) = vault_registry(g.clone(), e.clone());
        let before = (g.calls(), e.calls());
        for params in ["group", "prefix", "eco_balance", "hasgroup_admin"] {
            assert_eq!(registry.value("vault", params, None), None);
            assert_eq!(
                registry.value("vault", params, Some(soulshale_plugin::Uuid::from_u128(77))),
                None
            );
        }
        assert_eq!((g.calls(), e.calls()), before);
    }
}
