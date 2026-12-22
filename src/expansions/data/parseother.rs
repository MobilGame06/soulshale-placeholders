//! `%parseother_<player>_<placeholder>%`: a placeholder resolved for another online player.
//!
//! `<player>` is the name (case ignored) or the UUID (with or without hyphens, any case) of a
//! player the snapshot knows. `<placeholder>` is written without the surrounding `%`:
//! `%parseother_Steve_player_ping%`. Braces around it are accepted as in PlaceholderAPI's
//! docs, but write them escaped (`\{player_ping\}`): an unescaped `{player_ping}` is a nested
//! placeholder that the engine resolves first, for the player who asked, before `parseother`
//! sees it. A nested placeholder is how the *target* is chosen dynamically:
//! `%parseother_{player_name}_...%`. PlaceholderAPI's `unsafe` variant (target is itself a
//! placeholder) needs no special case here because nested resolution is always on; the
//! `unsafe_` prefix is accepted and ignored.
//!
//! Minecraft names may hold `_`, so every `_` is tried as the split between the player and the
//! placeholder, left to right; the first split with an online player whose placeholder
//! resolves wins. Nesting (`parseother` inside `parseother`) ends at the engine's depth limit.

use crate::engine::{Context, Expansion};
use crate::snapshot::PlayerData;

use super::parse_uuid;

/// Longest parameter text that is looked at, in bytes.
const MAX_PARAMS: usize = 1024;

/// The `parseother` expansion.
#[derive(Debug, Default)]
pub struct ParseOther;

fn find_player(cx: &Context<'_>, target: &str) -> Option<PlayerData> {
    let target = target.trim();
    if target.is_empty() {
        return None;
    }
    match parse_uuid(target) {
        Some(uuid) => cx.snapshot().player(uuid),
        None => cx.snapshot().player_by_name(target),
    }
}

/// `ns_params` from `ns_params`, `{ns_params}`, `\{ns_params\}` or `%ns_params%`.
fn inner_of(text: &str) -> Option<&str> {
    let mut text = text.trim();
    for (open, close) in [("\\{", "\\}"), ("{", "}"), ("%", "%")] {
        if let Some(rest) = text
            .strip_prefix(open)
            .and_then(|rest| rest.strip_suffix(close))
        {
            text = rest;
            break;
        }
    }
    let ok = !text.is_empty()
        && !text.contains(|c: char| c.is_whitespace() || matches!(c, '%' | '{' | '}' | '\\'));
    ok.then_some(text)
}

fn try_params(cx: &Context<'_>, params: &str) -> Option<String> {
    for (at, _) in params.match_indices('_') {
        let (target, rest) = (&params[..at], &params[at + 1..]);
        let Some(player) = find_player(cx, target) else {
            continue;
        };
        let Some(inner) = inner_of(rest) else {
            continue;
        };
        let token = format!("%{inner}%");
        let out = cx.resolve_with(Some(player.uuid), None, &token);
        if out != token {
            return Some(out);
        }
    }
    None
}

impl Expansion for ParseOther {
    fn identifier(&self) -> &str {
        "parseother"
    }

    fn author(&self) -> &str {
        super::AUTHOR
    }

    fn version(&self) -> &str {
        super::VERSION
    }

    fn description(&self) -> &str {
        "Resolves a placeholder for another online player"
    }

    fn placeholders(&self) -> Vec<String> {
        vec![
            "%parseother_<player>_<placeholder>%".into(),
            "%parseother_<uuid>_<placeholder>%".into(),
            "%parseother_unsafe_<player>_<placeholder>%".into(),
        ]
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        if params.len() > MAX_PARAMS {
            return None;
        }
        let unsafe_prefix = params
            .get(..7)
            .is_some_and(|p| p.eq_ignore_ascii_case("unsafe_"));
        if unsafe_prefix && let Some(out) = try_params(cx, &params[7..]) {
            return Some(out);
        }
        try_params(cx, params)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{add_player, registry, uuid};

    const NONE: &str = "";

    fn run(text: &str) -> String {
        // Asked by Alex (2), who has ping 90; Steve (1) has ping 40.
        registry(NONE).resolve_all(Some(uuid(2)), None, text)
    }

    #[test]
    fn resolves_for_the_named_player() {
        assert_eq!(run("%parseother_Steve_player_ping%"), "40");
        assert_eq!(run("%parseother_steve_player_name%"), "Steve");
        assert_eq!(run("%parseother_STEVE_player_name%"), "Steve");
        assert_eq!(run("%player_ping%"), "90");
    }

    #[test]
    fn braces_and_percent_wrappers_are_accepted() {
        assert_eq!(run("%parseother_Steve_\\{player_ping\\}%"), "40");
        // Escaped through the Bracket syntax of the host bridge: braces arrive literally.
        let r = registry(NONE);
        assert_eq!(
            r.host_value("parseother", "Steve_\\{player_ping\\}", Some(uuid(2)))
                .as_deref(),
            Some("40")
        );
    }

    #[test]
    fn unescaped_braces_resolve_for_the_asking_player_first() {
        // {player_ping} is Alex's 90, so the inner placeholder is "90": not a placeholder.
        assert_eq!(
            run("%parseother_Steve_{player_ping}%"),
            "%parseother_Steve_{player_ping}%"
        );
    }

    #[test]
    fn the_target_may_be_a_nested_placeholder() {
        assert_eq!(run("%parseother_{player_name}_player_ping%"), "90");
        assert_eq!(run("%parseother_unsafe_{player_name}_player_ping%"), "90");
    }

    #[test]
    fn uuid_in_every_common_form() {
        for form in [
            "00000000-0000-0000-0000-000000000001",
            "00000000000000000000000000000001",
        ] {
            assert_eq!(run(&format!("%parseother_{form}_player_name%")), "Steve");
        }
        assert_eq!(
            run("%parseother_00000000-0000-0000-0000-00000000000G_player_name%"),
            "%parseother_00000000-0000-0000-0000-00000000000G_player_name%"
        );
    }

    #[test]
    fn missing_or_offline_players_leave_the_text() {
        for text in [
            "%parseother_Nobody_player_name%",
            "%parseother_00000000-0000-0000-0000-0000000000ff_player_name%",
            "%parseother_Steve_nonexistent_x%",
            "%parseother_Steve%",
            "%parseother_Steve_%",
            "%parseother_%",
            "%parseother%",
            "%parseother__player_name%",
        ] {
            assert_eq!(run(text), text, "{text}");
        }
    }

    #[test]
    fn names_with_underscores_are_found() {
        let r = registry(NONE);
        add_player(&r, 3, "Dark_Knight", "world", 0.0, 0.0);
        add_player(&r, 4, "Dark", "world", 0.0, 0.0);
        assert_eq!(
            r.resolve_all(None, None, "%parseother_Dark_Knight_player_name%"),
            "Dark_Knight"
        );
        assert_eq!(
            r.resolve_all(None, None, "%parseother_Dark_player_name%"),
            "Dark"
        );
    }

    #[test]
    fn nesting_is_bounded() {
        let r = registry("[general]\nmax_depth = 3");
        let text = "%parseother_Steve_parseother_Alex_parseother_Steve_parseother_Alex_\
                    parseother_Steve_player_name%";
        let out = r.resolve_all(None, None, text);
        // Either resolved or left as written, never a loop or a panic.
        assert!(out == "Steve" || out.contains("parseother"), "{out}");
        let shallow = registry("[general]\nmax_depth = 1");
        assert_eq!(
            shallow.resolve_all(None, None, "%parseother_Steve_parseother_Alex_player_name%"),
            "%parseother_Steve_parseother_Alex_player_name%"
        );
        let two = registry(NONE);
        assert_eq!(
            two.resolve_all(None, None, "%parseother_Steve_parseother_Alex_player_name%"),
            "Alex"
        );
    }

    #[test]
    fn unicode_and_huge_input_do_not_panic() {
        assert_eq!(
            run("%parseother_Stéve_player_name%"),
            "%parseother_Stéve_player_name%"
        );
        assert_eq!(run("%parseother_日本語_🌍_x%"), "%parseother_日本語_🌍_x%");
        let huge = format!("%parseother_Steve_{}%", "a_".repeat(2000));
        assert_eq!(run(&huge), huge);
        let r = registry(NONE);
        assert_eq!(r.host_value("parseother", &"_".repeat(5000), None), None);
        assert_eq!(r.host_value("parseother", "UNS", None), None);
        assert_eq!(r.host_value("parseother", "ünsafe_x", None), None);
    }

    #[test]
    fn other_namespaces_with_params_work() {
        let r = registry(NONE);
        assert_eq!(
            r.resolve_all(Some(uuid(2)), None, "%parseother_Steve_custom_missing%"),
            "%parseother_Steve_custom_missing%"
        );
    }
}
