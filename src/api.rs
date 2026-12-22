//! The text API of this plugin, usable by every part of the crate (commands, expansions)
//! without going through `PlaceholderAPI`-style statics of another plugin.
//!
//! The functions use the registry that `load` installs. Before that (or after `disable`) they
//! return the text unchanged. [`contains`] needs no registry.
//!
//! Other plugins do not link this crate: they reach the same resolver through the host
//! (`resolve_placeholders`, `placeholder`), because every enabled expansion registers its
//! namespace there.

use std::sync::RwLock;

use soulshale_plugin::Uuid;

use crate::engine::{Registry, parse};

static GLOBAL: RwLock<Option<Registry>> = RwLock::new(None);

/// Makes `registry` the one the functions of this module use.
pub fn install(registry: Registry) {
    *GLOBAL.write().unwrap_or_else(|e| e.into_inner()) = Some(registry);
}

/// Forgets the installed registry.
pub fn uninstall() {
    *GLOBAL.write().unwrap_or_else(|e| e.into_inner()) = None;
}

/// The installed registry.
pub fn registry() -> Option<Registry> {
    GLOBAL.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Resolves `%identifier_params%` placeholders (with `{}` nested in their parameters).
pub fn parse(player: Option<Uuid>, text: &str) -> String {
    match registry() {
        Some(registry) => registry.resolve_text(player, None, text),
        None => text.to_owned(),
    }
}

/// Resolves `{identifier_params}` placeholders.
pub fn parse_bracket(player: Option<Uuid>, text: &str) -> String {
    match registry() {
        Some(registry) => registry.resolve_brackets(player, None, text),
        None => text.to_owned(),
    }
}

/// Resolves both syntaxes in one pass.
pub fn parse_all(player: Option<Uuid>, text: &str) -> String {
    match registry() {
        Some(registry) => registry.resolve_all(player, None, text),
        None => text.to_owned(),
    }
}

/// Resolves placeholders for two players: `%rel_<identifier>_<params>%` asks an expansion
/// with `player` set to `a` and `other` set to `b`.
pub fn parse_relational(a: Uuid, b: Uuid, text: &str) -> String {
    match registry() {
        Some(registry) => registry.resolve_all(Some(a), Some(b), text),
        None => text.to_owned(),
    }
}

/// Whether the text holds a placeholder of either syntax.
pub fn contains(text: &str) -> bool {
    parse::contains_placeholders(text, parse::Syntax::Both)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::engine::{Context, Expansion};
    use crate::settings::Settings;
    use crate::snapshot::Snapshot;

    struct Who;

    impl Expansion for Who {
        fn identifier(&self) -> &str {
            "who"
        }
        fn author(&self) -> &str {
            "test"
        }
        fn version(&self) -> &str {
            "1"
        }
        fn placeholders(&self) -> Vec<String> {
            vec!["%who_x%".into()]
        }
        fn request(&self, cx: &Context<'_>, _params: &str) -> Option<String> {
            Some(format!(
                "{}+{}",
                cx.player.map_or(0, |u| u.to_u128()),
                cx.other.map_or(0, |u| u.to_u128())
            ))
        }
    }

    #[test]
    fn the_api_uses_the_installed_registry() {
        // One test owns the global: parallel tests would race on it.
        assert_eq!(parse(None, "%who_x%"), "%who_x%");
        let registry = Registry::new(Settings::default(), Snapshot::new());
        registry.register(Arc::new(Who), "test").unwrap();
        install(registry);
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        assert_eq!(parse(Some(a), "%who_x%"), "1+0");
        assert_eq!(parse(Some(a), "{who_x}"), "{who_x}");
        assert_eq!(parse_bracket(Some(a), "{who_x}"), "1+0");
        assert_eq!(parse_all(Some(a), "%who_x% {who_x}"), "1+0 1+0");
        assert_eq!(parse_relational(a, b, "%who_x%"), "1+2");
        uninstall();
        assert!(registry_is_gone());
    }

    fn registry_is_gone() -> bool {
        registry().is_none()
    }

    #[test]
    fn contains_checks_both_syntaxes() {
        assert!(contains("%a_b%"));
        assert!(contains("{a_b}"));
        assert!(!contains("100% sure {}"));
    }
}
