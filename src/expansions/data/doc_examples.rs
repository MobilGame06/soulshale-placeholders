//! The `[[custom.placeholder]]` examples of the README and `docs/ref/data.md`, run through the
//! real config reader and the real `custom` expansion. If an example in the documentation
//! changes, change it here too.

use std::sync::Arc;

use super::testutil::{Fake, registry, uuid};
use crate::engine::Registry;

/// A registry for `config` where `player` also knows `gamemode` and `server` answers
/// `online`. Steve (1) has ping 40 and Alex (2) ping 90.
fn docs_registry(config: &str) -> Registry {
    let r = registry(config);
    r.register(
        Arc::new(Fake {
            id: "player",
            f: Box::new(|cx, p| {
                let data = cx.snapshot().player(cx.player?)?;
                match p {
                    "name" => Some(data.name),
                    "ping" => Some(data.ping.to_string()),
                    "level" => Some((data.ping / 10).to_string()),
                    "gamemode" => Some(
                        if data.name == "Steve" {
                            "creative"
                        } else {
                            "survival"
                        }
                        .to_owned(),
                    ),
                    _ => None,
                }
            }),
        }),
        "test",
    )
    .unwrap();
    r.register(
        Arc::new(Fake {
            id: "server",
            f: Box::new(|_, p| (p == "online").then(|| "2".to_owned())),
        }),
        "test",
    )
    .unwrap();
    r
}

fn text(r: &Registry, player: u128, placeholder: &str) -> String {
    r.resolve_all(Some(uuid(player)), None, placeholder)
}

#[test]
fn static_example() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "motto"
type = "static"
value = "Play fair"
"#,
    );
    assert_eq!(text(&r, 1, "%custom_motto%"), "Play fair");
    assert_eq!(text(&r, 1, "{custom_motto}"), "Play fair");
}

#[test]
fn static_with_nested_placeholders() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "greeting"
value = "Welcome, {player_name}! Your ping is %player_ping% ms."
"#,
    );
    assert_eq!(
        text(&r, 1, "%custom_greeting%"),
        "Welcome, Steve! Your ping is 40 ms."
    );
}

#[test]
fn format_example() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "banner"
type = "format"
template = "&6[&e{player_name}&6] &7online: &f{server_online}"
"#,
    );
    assert_eq!(
        text(&r, 1, "%custom_banner%"),
        "\u{a7}6[\u{a7}eSteve\u{a7}6] \u{a7}7online: \u{a7}f2"
    );
}

#[test]
fn list_example() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "tips"
type = "list"
mode = "cycle"
values = ["Use /home", "Vote for rewards", "Be kind"]
interval_ms = 5000
"#,
    );
    assert_eq!(text(&r, 1, "%custom_tips_1%"), "Use /home");
    assert_eq!(text(&r, 1, "%custom_tips_2%"), "Vote for rewards");
    assert_eq!(text(&r, 1, "%custom_tips_3%"), "Be kind");
    assert_eq!(text(&r, 1, "%custom_tips_4%"), "");
    assert_eq!(text(&r, 1, "%custom_tips_count%"), "3");
    let now = text(&r, 1, "%custom_tips%");
    assert!(["Use /home", "Vote for rewards", "Be kind"].contains(&now.as_str()));
    let random = text(&r, 1, "%custom_tips_random%");
    assert!(["Use /home", "Vote for rewards", "Be kind"].contains(&random.as_str()));
}

#[test]
fn list_in_index_mode() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "medal"
type = "list"
mode = "index"
index = "{player_level}"
values = ["Bronze", "Silver", "Gold", "Platinum", "Diamond"]
"#,
    );
    // Steve's level is 4 (ping 40 divided by 10): the fourth value.
    assert_eq!(text(&r, 1, "%custom_medal%"), "Platinum");
    // Alex's level is 9: past the end is empty.
    assert_eq!(text(&r, 2, "%custom_medal%"), "");
}

#[test]
fn conditional_example() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "rank"
type = "conditional"
else = "Newcomer"
[[custom.placeholder.rules]]
if = "{player_ping} < 50"
then = "Fast"
[[custom.placeholder.rules]]
all = ["{player_ping} < 150", "{player_name} startswith A"]
then = "Okay"
"#,
    );
    assert_eq!(text(&r, 1, "%custom_rank%"), "Fast");
    assert_eq!(text(&r, 2, "%custom_rank%"), "Okay");
    // Nobody: the player placeholders do not resolve, no rule holds.
    assert_eq!(r.resolve_all(None, None, "%custom_rank%"), "Newcomer");
}

#[test]
fn conditional_with_any_and_quotes() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "vip"
type = "conditional"
[[custom.placeholder.rules]]
any = ["{player_name} == Steve", "{player_ping} >= 200"]
then = "VIP"
[[custom.placeholder.rules]]
if = "!{player_gamemode} == survival"
then = "Builder"
"#,
    );
    assert_eq!(text(&r, 1, "%custom_vip%"), "VIP");
    // No rule holds for Alex and there is no `else`: the empty text.
    assert_eq!(text(&r, 2, "%custom_vip%"), "");
}

#[test]
fn map_example() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "mode"
type = "map"
input = "{player_gamemode}"
default = "Unknown"
[custom.placeholder.cases]
survival = "Surviving"
creative = "Building"
"#,
    );
    assert_eq!(text(&r, 1, "%custom_mode%"), "Building");
    assert_eq!(text(&r, 2, "%custom_mode%"), "Surviving");
}

#[test]
fn map_without_input_takes_the_argument() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "tier"
type = "map"
default = "Free"
ignore_case = true
[custom.placeholder.cases]
gold = "&6Gold"
silver = "&7Silver"
"#,
    );
    assert_eq!(text(&r, 1, "%custom_tier_gold%"), "&6Gold");
    assert_eq!(text(&r, 1, "%custom_tier_GOLD%"), "&6Gold");
    assert_eq!(text(&r, 1, "%custom_tier_bronze%"), "Free");
}

#[test]
fn animation_example() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "spinner"
type = "animation"
mode = "loop"
frames = ["|", "/", "-", "\\"]
interval_ticks = 5
"#,
    );
    assert_eq!(text(&r, 1, "%custom_spinner_1%"), "|");
    assert_eq!(text(&r, 1, "%custom_spinner_2%"), "/");
    assert_eq!(text(&r, 1, "%custom_spinner_3%"), "-");
    assert_eq!(text(&r, 1, "%custom_spinner_4%"), "\\");
    assert_eq!(text(&r, 1, "%custom_spinner_count%"), "4");
    let frame: usize = text(&r, 1, "%custom_spinner_frame%").parse().unwrap();
    assert!((1..=4).contains(&frame));
    assert!(["|", "/", "-", "\\"].contains(&text(&r, 1, "%custom_spinner%").as_str()));
}

#[test]
fn pingpong_animation_is_accepted() {
    let r = docs_registry(
        r#"
[[custom.placeholder]]
id = "wave"
type = "animation"
mode = "pingpong"
frames = [".", "..", "..."]
interval_ms = 250
"#,
    );
    assert_eq!(text(&r, 1, "%custom_wave_count%"), "3");
    assert_eq!(text(&r, 1, "%custom_wave_3%"), "...");
}

#[test]
fn every_kind_loads_without_warnings() {
    let config = r#"
[[custom.placeholder]]
id = "motto"
value = "Play fair"
[[custom.placeholder]]
id = "banner"
type = "format"
template = "&6{player_name}"
[[custom.placeholder]]
id = "tips"
type = "list"
values = ["a", "b"]
interval_ms = 5000
[[custom.placeholder]]
id = "spinner"
type = "animation"
frames = ["|", "/"]
interval_ticks = 5
[[custom.placeholder]]
id = "rank"
type = "conditional"
else = "x"
[[custom.placeholder.rules]]
if = "{player_ping} < 50"
then = "Fast"
[[custom.placeholder]]
id = "mode"
type = "map"
input = "{player_gamemode}"
[custom.placeholder.cases]
survival = "S"
"#;
    let settings = super::testutil::settings(config);
    assert!(settings.warnings.is_empty(), "{:?}", settings.warnings);
    let (defs, warnings) = super::custom::parse_definitions(&settings.custom);
    assert!(warnings.is_empty(), "{warnings:?}");
    let kinds: Vec<&str> = defs.iter().map(|d| d.kind_name()).collect();
    assert_eq!(
        kinds,
        [
            "static",
            "format",
            "list",
            "animation",
            "conditional",
            "map"
        ]
    );
}

#[test]
fn bad_entries_are_skipped_with_a_warning() {
    let settings = super::testutil::settings(
        r#"
[[custom.placeholder]]
id = "bad_id"
value = "x"
[[custom.placeholder]]
id = "ok"
value = "y"
"#,
    );
    let (defs, warnings) = super::custom::parse_definitions(&settings.custom);
    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].id(), "ok");
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("bad_id"), "{warnings:?}");
}
