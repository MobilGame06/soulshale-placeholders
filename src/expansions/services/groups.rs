//! `%groups_...%`: groups, prefixes, suffixes and meta values of whoever provides the host's
//! groups contract (`soulshale-perms` or another plugin).

use std::sync::Arc;

use soulshale_plugin::Uuid;

use super::{GroupsSource, Holder, Reply, Unavailable, Value, after, online_player, same_name};
use crate::engine::{Context, Expansion};

/// Separator of lists when none is given.
pub(super) const DEFAULT_SEPARATOR: &str = ", ";

// Logic shared with the `vault` expansion.

/// A text value of a holder; no value is the empty text.
pub(super) fn text(src: &dyn GroupsSource, holder: Holder<'_>, value: Value<'_>) -> Reply<String> {
    src.value(holder, value).map(Option::unwrap_or_default)
}

/// The primary group of a player ("" when it has none).
pub(super) fn primary(src: &dyn GroupsSource, player: Uuid) -> Reply<String> {
    text(src, Holder::Player(player), Value::Primary)
}

/// The groups of a player.
pub(super) fn groups_of(src: &dyn GroupsSource, player: Uuid) -> Reply<Vec<String>> {
    src.of(player)
}

/// Whether the player is in `group` (case-insensitive).
pub(super) fn is_in(src: &dyn GroupsSource, player: Uuid, group: &str) -> Reply<bool> {
    Ok(src.of(player)?.iter().any(|g| same_name(g, group)))
}

/// Whether `group` is the player's primary group (case-insensitive).
pub(super) fn is_primary(src: &dyn GroupsSource, player: Uuid, group: &str) -> Reply<bool> {
    let primary = primary(src, player)?;
    Ok(!primary.is_empty() && same_name(&primary, group))
}

/// The spelling of `name` the provider uses, when it lists the group; else `name` as given.
pub(super) fn canonical(src: &dyn GroupsSource, name: &str) -> String {
    match src.all() {
        Ok(all) => all
            .into_iter()
            .find(|g| same_name(g, name))
            .unwrap_or_else(|| name.to_owned()),
        Err(Unavailable) => name.to_owned(),
    }
}

/// A group's prefix or suffix.
pub(super) fn group_decoration(
    src: &dyn GroupsSource,
    group: &str,
    value: Value<'_>,
) -> Reply<String> {
    if group.is_empty() {
        return Err(Unavailable);
    }
    let name = canonical(src, group);
    text(src, Holder::Group(&name), value)
}

/// The expansion `groups`.
pub(super) struct GroupsExpansion {
    src: Arc<dyn GroupsSource>,
}

impl GroupsExpansion {
    pub(super) fn new(src: Arc<dyn GroupsSource>) -> Self {
        Self { src }
    }

    fn answer(&self, cx: &Context<'_>, params: &str) -> Reply<String> {
        let src = self.src.as_ref();
        let lower = params.to_ascii_lowercase();
        match lower.as_str() {
            "primary" => return primary(src, player(cx)?),
            "prefix" => return text(src, Holder::Player(player(cx)?), Value::Prefix),
            "suffix" => return text(src, Holder::Player(player(cx)?), Value::Suffix),
            "list" => return Ok(groups_of(src, player(cx)?)?.join(DEFAULT_SEPARATOR)),
            "count" => return Ok(groups_of(src, player(cx)?)?.len().to_string()),
            "all" => return Ok(src.all()?.join(DEFAULT_SEPARATOR)),
            _ => {}
        }
        if let Some(key) = after(params, "meta_") {
            if key.is_empty() {
                return Err(Unavailable);
            }
            return text(src, Holder::Player(player(cx)?), Value::Meta(key));
        }
        if let Some(sep) = after(params, "list_") {
            return Ok(groups_of(src, player(cx)?)?.join(sep));
        }
        if let Some(sep) = after(params, "all_") {
            return Ok(src.all()?.join(sep));
        }
        if let Some(group) = after(params, "in_") {
            if group.is_empty() {
                return Err(Unavailable);
            }
            let yes = is_in(src, player(cx)?, group)?;
            return Ok(cx.bool_text(yes));
        }
        if let Some(group) = after(params, "group_prefix_") {
            return group_decoration(src, group, Value::Prefix);
        }
        if let Some(group) = after(params, "group_suffix_") {
            return group_decoration(src, group, Value::Suffix);
        }
        Err(Unavailable)
    }
}

fn player(cx: &Context<'_>) -> Reply<Uuid> {
    online_player(cx).ok_or(Unavailable)
}

impl Expansion for GroupsExpansion {
    fn identifier(&self) -> &str {
        "groups"
    }

    fn author(&self) -> &str {
        "Soulshale"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Groups, prefixes, suffixes and meta of the server's groups provider (optional)"
    }

    fn placeholders(&self) -> Vec<String> {
        [
            "primary",
            "prefix",
            "suffix",
            "meta_<key>",
            "list",
            "list_<separator>",
            "count",
            "in_<group>",
            "group_prefix_<group>",
            "group_suffix_<group>",
            "all",
            "all_<separator>",
        ]
        .iter()
        .map(|p| format!("%groups_{p}%"))
        .collect()
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        self.answer(cx, params).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeGroups, groups_registry};
    use super::*;

    fn p(fake: &Arc<FakeGroups>, params: &str) -> Option<String> {
        let (registry, player) = groups_registry(fake.clone());
        registry.value("groups", params, Some(player))
    }

    fn staff() -> Arc<FakeGroups> {
        let fake = FakeGroups::new();
        fake.set_groups(&["Admin", "Default", "Build Team"]);
        fake.set_all(&["Admin", "Default", "Build Team", "Mod"]);
        fake.set_player_value("primary", "Admin");
        fake.set_player_value("prefix", "&c[Admin] ");
        fake.set_player_value("suffix", "!");
        fake.set_player_value("meta:rank_color", "red");
        fake.set_group_value("Admin", "prefix", "&4A");
        fake.set_group_value("Build Team", "suffix", "bt");
        fake
    }

    #[test]
    fn basic_values() {
        let f = staff();
        assert_eq!(p(&f, "primary").as_deref(), Some("Admin"));
        assert_eq!(p(&f, "PREFIX").as_deref(), Some("&c[Admin] "));
        assert_eq!(p(&f, "suffix").as_deref(), Some("!"));
        assert_eq!(p(&f, "count").as_deref(), Some("3"));
        assert_eq!(p(&f, "list").as_deref(), Some("Admin, Default, Build Team"));
        assert_eq!(
            p(&f, "all").as_deref(),
            Some("Admin, Default, Build Team, Mod")
        );
    }

    #[test]
    fn list_separator_is_kept_as_given() {
        let f = staff();
        assert_eq!(p(&f, "list_|").as_deref(), Some("Admin|Default|Build Team"));
        assert_eq!(
            p(&f, "list_ - ").as_deref(),
            Some("Admin - Default - Build Team")
        );
        assert_eq!(p(&f, "list_").as_deref(), Some("AdminDefaultBuild Team"));
        assert_eq!(
            p(&f, "all_/").as_deref(),
            Some("Admin/Default/Build Team/Mod")
        );
    }

    #[test]
    fn membership_ignores_case_and_allows_spaces_and_unicode() {
        let f = staff();
        f.set_groups(&["Admin", "Ärzte"]);
        assert_eq!(p(&f, "in_admin").as_deref(), Some("yes"));
        assert_eq!(p(&f, "in_ADMIN").as_deref(), Some("yes"));
        assert_eq!(p(&f, "in_ärzte").as_deref(), Some("yes"));
        assert_eq!(p(&f, "in_mod").as_deref(), Some("no"));
        f.set_groups(&["Build Team"]);
        assert_eq!(p(&f, "in_build team").as_deref(), Some("yes"));
        assert_eq!(p(&f, "in_").as_deref(), None);
    }

    #[test]
    fn meta_keeps_underscores_and_case_of_the_key() {
        let f = staff();
        assert_eq!(p(&f, "meta_rank_color").as_deref(), Some("red"));
        assert_eq!(p(&f, "META_rank_color").as_deref(), Some("red"));
        assert_eq!(p(&f, "meta_missing_key").as_deref(), Some(""));
        assert_eq!(p(&f, "meta_").as_deref(), None);
    }

    #[test]
    fn group_prefix_resolves_the_providers_spelling() {
        let f = staff();
        assert_eq!(p(&f, "group_prefix_admin").as_deref(), Some("&4A"));
        assert_eq!(p(&f, "group_prefix_ADMIN").as_deref(), Some("&4A"));
        assert_eq!(p(&f, "group_suffix_build team").as_deref(), Some("bt"));
        assert_eq!(p(&f, "group_prefix_nobody").as_deref(), Some(""));
        assert_eq!(p(&f, "group_prefix_").as_deref(), None);
    }

    #[test]
    fn no_provider_leaves_the_text() {
        let f = FakeGroups::unavailable();
        for params in [
            "primary",
            "prefix",
            "suffix",
            "list",
            "count",
            "all",
            "in_admin",
            "meta_x",
            "group_prefix_a",
            "list_,",
        ] {
            assert_eq!(p(&f, params), None, "{params}");
        }
    }

    #[test]
    fn provider_errors_leave_the_text_and_never_panic() {
        let f = staff();
        f.fail_values(true);
        assert_eq!(p(&f, "primary"), None);
        assert_eq!(p(&f, "meta_rank_color"), None);
        assert_eq!(p(&f, "group_prefix_admin"), None);
        assert_eq!(p(&f, "list").as_deref(), Some("Admin, Default, Build Team"));
        // the listing fails but values work
        f.fail_values(false);
        f.fail_lists(true);
        assert_eq!(p(&f, "list"), None);
        assert_eq!(p(&f, "in_admin"), None);
        assert_eq!(p(&f, "all"), None);
        // spelling lookup fails: the name is used as given
        assert_eq!(p(&f, "group_prefix_Admin").as_deref(), Some("&4A"));
        assert_eq!(p(&f, "prefix").as_deref(), Some("&c[Admin] "));
    }

    #[test]
    fn unknown_names_stay() {
        let f = staff();
        assert_eq!(p(&f, "nothing"), None);
        assert_eq!(p(&f, ""), None);
        assert_eq!(p(&f, "primaryx"), None);
    }

    #[test]
    fn a_player_without_values_gets_empty_text() {
        let f = FakeGroups::new();
        assert_eq!(p(&f, "primary").as_deref(), Some(""));
        assert_eq!(p(&f, "list").as_deref(), Some(""));
        assert_eq!(p(&f, "count").as_deref(), Some("0"));
    }

    #[test]
    fn offline_unknown_and_console_players_are_never_asked() {
        let f = staff();
        let (registry, _online) = groups_registry(f.clone());
        let stranger = Uuid::from_u128(999);
        let before = f.calls();
        for params in ["primary", "prefix", "list", "count", "in_admin", "meta_x"] {
            assert_eq!(registry.value("groups", params, Some(stranger)), None);
            assert_eq!(registry.value("groups", params, None), None);
        }
        assert_eq!(f.calls(), before);
        // server-wide placeholders need no player
        assert_eq!(
            registry.value("groups", "all", None).as_deref(),
            Some("Admin, Default, Build Team, Mod")
        );
        assert_eq!(
            registry
                .value("groups", "group_prefix_admin", None)
                .as_deref(),
            Some("&4A")
        );
    }

    #[test]
    fn very_long_lists_are_joined_whole() {
        let f = FakeGroups::new();
        let names: Vec<String> = (0..5000).map(|i| format!("group{i}")).collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        f.set_groups(&refs);
        let out = p(&f, "list").expect("answers");
        assert!(out.starts_with("group0, group1"));
        assert!(out.ends_with("group4999"));
        assert_eq!(p(&f, "count").as_deref(), Some("5000"));
    }

    #[test]
    fn booleans_follow_the_configured_words() {
        let f = staff();
        let (registry, player) = groups_registry(f);
        let mut s = crate::settings::Settings::default();
        s.format.true_text = "on".into();
        s.format.false_text = "off".into();
        registry.set_settings(s);
        assert_eq!(
            registry
                .value("groups", "in_admin", Some(player))
                .as_deref(),
            Some("on")
        );
        assert_eq!(
            registry.value("groups", "in_zzz", Some(player)).as_deref(),
            Some("off")
        );
    }
}
