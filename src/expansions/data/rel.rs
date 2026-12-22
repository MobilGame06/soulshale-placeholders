//! `%rel_<...>%`: placeholders about two players.
//!
//! The first player is the viewer ([`Context::player`]), the second the other one
//! ([`Context::other`]); `/papi parserel` and [`crate::api::parse_relational`] set both.
//!
//! Built in (they need both players in the snapshot, else the text stays):
//!
//! | placeholder | answer |
//! |---|---|
//! | `%rel_distance%`, `%rel_distance_<decimals>%` | distance in blocks, `-1` across worlds |
//! | `%rel_distance_blocks%` | the distance rounded down to a whole number |
//! | `%rel_same_world%`, `%rel_same_dimension%` | the configured true / false word |
//! | `%rel_same_gamemode%` (also `%rel_gamemode_same%`) | the configured true / false word |
//! | `%rel_ping_diff%` | the ping of the viewer minus the ping of the other |
//!
//! Anything else is `%rel_<namespace>_<params>%`: the placeholder `%<namespace>_<params>%` is
//! resolved with the same two players, so an expansion that wants to answer relationally just
//! reads [`Context::other`] (this is how PlaceholderAPI's `Relational` is mapped, without a
//! second trait). Expansions that ignore `other` answer for the first player, so
//! `%rel_player_name%` is the viewer's name. `%rel_other_<namespace>_<params>%` swaps the two
//! players: `%rel_other_player_name%` is the name of the second one.
//!
//! The built-in names win over a namespace of the same name; `rel` and `other` are reserved.

use crate::engine::{Context, Expansion, format};
use crate::snapshot::PlayerData;

/// The `rel` expansion.
#[derive(Debug, Default)]
pub struct Rel;

fn both(cx: &Context<'_>) -> Option<(PlayerData, PlayerData)> {
    let a = cx.snapshot().player(cx.player?)?;
    let b = cx.snapshot().player(cx.other?)?;
    Some((a, b))
}

fn same_world(a: &PlayerData, b: &PlayerData) -> bool {
    match (&a.world, &b.world) {
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        _ => true,
    }
}

/// The distance, or `None` across worlds.
fn distance(a: &PlayerData, b: &PlayerData) -> Option<f64> {
    if !same_world(a, b) {
        return None;
    }
    let (dx, dy, dz) = (a.x - b.x, a.y - b.y, a.z - b.z);
    Some((dx * dx + dy * dy + dz * dz).sqrt())
}

/// `%ns_params%` resolved for `(player, other)`, or `None` when nobody answers.
fn generic(cx: &Context<'_>, params: &str, swap: bool) -> Option<String> {
    let ok = !params.is_empty()
        && params.len() <= 1024
        && !params.contains(|c: char| c.is_whitespace() || matches!(c, '%' | '{' | '}'));
    if !ok {
        return None;
    }
    let (ns, _) = params.split_once('_').unwrap_or((params, ""));
    if ns.eq_ignore_ascii_case("rel") {
        return None;
    }
    let (first, second) = if swap {
        (cx.other?, cx.player)
    } else {
        (cx.player?, cx.other)
    };
    let token = format!("%{params}%");
    let out = cx.resolve_with(Some(first), second, &token);
    (out != token).then_some(out)
}

impl Expansion for Rel {
    fn identifier(&self) -> &str {
        "rel"
    }

    fn author(&self) -> &str {
        super::AUTHOR
    }

    fn version(&self) -> &str {
        super::VERSION
    }

    fn description(&self) -> &str {
        "Relational placeholders: two players"
    }

    fn placeholders(&self) -> Vec<String> {
        [
            "%rel_distance%",
            "%rel_distance_<decimals>%",
            "%rel_distance_blocks%",
            "%rel_same_world%",
            "%rel_same_dimension%",
            "%rel_same_gamemode%",
            "%rel_ping_diff%",
            "%rel_<namespace>_<params>%",
            "%rel_other_<namespace>_<params>%",
        ]
        .map(String::from)
        .to_vec()
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        let lower = params.to_ascii_lowercase();
        let decimals = lower
            .strip_prefix("distance_")
            .and_then(|d| d.parse::<usize>().ok());
        match lower.as_str() {
            "distance" | "distance_blocks" | "same_world" | "same_dimension" | "same_gamemode"
            | "gamemode_same" | "ping_diff" => {}
            _ if decimals.is_some_and(|d| d <= 10) => {}
            _ => {
                return match lower.strip_prefix("other_") {
                    Some(_) => generic(cx, &params[6..], true),
                    None => generic(cx, params, false),
                };
            }
        }
        let (a, b) = both(cx)?;
        Some(match lower.as_str() {
            "distance_blocks" => match distance(&a, &b) {
                Some(d) => format!("{}", d.floor() as i64),
                None => "-1".into(),
            },
            "same_world" => cx.bool_text(same_world(&a, &b)),
            "same_dimension" => cx.bool_text(a.dimension == b.dimension),
            "same_gamemode" | "gamemode_same" => cx.bool_text(a.game_mode == b.game_mode),
            "ping_diff" => (i64::from(a.ping) - i64::from(b.ping)).to_string(),
            _ => {
                let places = decimals.unwrap_or(cx.settings().format.number_decimals);
                match distance(&a, &b) {
                    Some(d) => format::number(d, places, false),
                    None => "-1".into(),
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{add_player, registry, uuid};
    use crate::engine::Registry;

    fn world() -> Registry {
        let r = registry("");
        add_player(&r, 10, "Near", "world", 0.0, 0.0);
        add_player(&r, 11, "Far", "world", 3.0, 4.0);
        add_player(&r, 12, "Nether", "world_nether", 0.0, 0.0);
        r.snapshot().update_player(uuid(11), |p| {
            p.game_mode = 1;
            p.dimension = Some("minecraft:overworld".into());
        });
        r
    }

    fn rel(r: &Registry, a: u128, b: u128, text: &str) -> String {
        r.resolve_all(Some(uuid(a)), Some(uuid(b)), text)
    }

    #[test]
    fn distance_between_two_players() {
        let r = world();
        assert_eq!(rel(&r, 10, 11, "%rel_distance%"), "5.00");
        assert_eq!(rel(&r, 11, 10, "%rel_distance_3%"), "5.000");
        assert_eq!(rel(&r, 10, 11, "%rel_distance_blocks%"), "5");
        assert_eq!(rel(&r, 10, 10, "%rel_distance%"), "0.00");
        assert_eq!(
            rel(&r, 10, 12, "%rel_distance%|%rel_distance_blocks%"),
            "-1|-1"
        );
        assert_eq!(rel(&r, 10, 11, "%rel_distance_99%"), "%rel_distance_99%");
    }

    #[test]
    fn comparisons() {
        let r = world();
        assert_eq!(rel(&r, 10, 11, "%rel_same_world%"), "yes");
        assert_eq!(rel(&r, 10, 12, "%rel_same_world%"), "no");
        assert_eq!(rel(&r, 10, 11, "%rel_same_gamemode%"), "no");
        assert_eq!(rel(&r, 10, 12, "%rel_gamemode_same%"), "yes");
        assert_eq!(rel(&r, 10, 11, "%rel_same_dimension%"), "no");
        assert_eq!(rel(&r, 1, 2, "%rel_ping_diff%"), "-50");
        assert_eq!(rel(&r, 1, 2, "%REL_PING_DIFF%"), "-50");
    }

    #[test]
    fn missing_players_leave_the_text() {
        let r = world();
        for text in ["%rel_distance%", "%rel_same_world%", "%rel_ping_diff%"] {
            assert_eq!(r.resolve_all(Some(uuid(10)), None, text), text);
            assert_eq!(r.resolve_all(None, Some(uuid(10)), text), text);
            assert_eq!(r.resolve_all(Some(uuid(10)), Some(uuid(99)), text), text);
            assert_eq!(r.resolve_all(Some(uuid(99)), Some(uuid(10)), text), text);
            assert_eq!(r.resolve_all(None, None, text), text);
        }
    }

    #[test]
    fn other_namespaces_see_both_players() {
        let r = world();
        r.register(
            std::sync::Arc::new(super::super::testutil::Fake {
                id: "pair",
                f: Box::new(|cx, _| {
                    Some(format!(
                        "{}/{}",
                        cx.player.map_or(0, |u| u.to_u128()),
                        cx.other.map_or(0, |u| u.to_u128())
                    ))
                }),
            }),
            "test",
        )
        .unwrap();
        assert_eq!(rel(&r, 1, 2, "%rel_pair_x%"), "1/2");
        assert_eq!(rel(&r, 1, 2, "%rel_other_pair_x%"), "2/1");
        // Without a second player the first one is used.
        assert_eq!(r.resolve_all(Some(uuid(1)), None, "%rel_pair_x%"), "1/0");
        assert_eq!(
            r.resolve_all(Some(uuid(1)), None, "%rel_other_pair_x%"),
            "%rel_other_pair_x%"
        );
    }

    #[test]
    fn generic_form_answers_for_the_first_player_or_stays() {
        let r = world();
        assert_eq!(rel(&r, 1, 2, "%rel_player_name%"), "Steve");
        assert_eq!(rel(&r, 1, 2, "%rel_other_player_name%"), "Alex");
        assert_eq!(rel(&r, 1, 2, "%rel_nothing_here%"), "%rel_nothing_here%");
        assert_eq!(rel(&r, 1, 2, "%rel_rel_distance%"), "%rel_rel_distance%");
        assert_eq!(rel(&r, 1, 2, "%rel%"), "%rel%");
        assert_eq!(rel(&r, 1, 2, "%rel_%"), "%rel_%");
        assert_eq!(rel(&r, 1, 2, "%rel_other_%"), "%rel_other_%");
    }

    #[test]
    fn unicode_params_do_not_panic() {
        let r = world();
        assert_eq!(rel(&r, 1, 2, "%rel_ünicode_日本%"), "%rel_ünicode_日本%");
        assert_eq!(r.host_value("rel", "other_é", Some(uuid(1))), None);
        assert_eq!(r.host_value("rel", "OTHER_é", Some(uuid(1))), None);
    }
}
