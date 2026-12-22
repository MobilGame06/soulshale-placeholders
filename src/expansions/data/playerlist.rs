//! `%playerlist_<action>,<type>,...%`: lists, counts and entries of the online players.
//!
//! Fields are separated by `,` (a placeholder may not contain white space, and `_` already
//! separates the namespace from the parameters). Empty fields take their default.
//!
//! | placeholder | answer |
//! |---|---|
//! | `list,<type>,<separator>,<limit>,<sort>` | the names, joined by the separator |
//! | `amount,<type>` (also `count`) | how many |
//! | `entry,<type>,<n>,<sort>` (also `get`) | the n-th name (from 1), empty past the end |
//! | `has,<type>,<name>` | whether the name is in the list (true / false word) |
//!
//! Types: `online`, `others` (not the player asking), `world:<name>`, `dimension:<key>`,
//! `gamemode:<name>`, `op`, `nonop`, `alive`, `nearby:<radius>` (same world as the player
//! asking, within the radius in blocks, not the player themselves).
//!
//! Sort: `name` (default), `ping`, `joined`, `distance` (from the player asking), each with an
//! optional `:desc`. Ties fall back to the name and then the UUID, so the order is stable.
//!
//! Separator: `\s` is a space, `\c` a comma, `\n` a new line, `\t` a tab, `\\` a backslash;
//! the default is `, ` (comma and space). The limit is at most [`MAX_LIMIT`] names.

use std::cmp::Ordering;

use crate::engine::{Context, Expansion};
use crate::snapshot::{PlayerData, game_mode_name};

/// The most names one `list` returns, whatever the limit says.
pub const MAX_LIMIT: usize = 500;
/// Longest separator in bytes.
const MAX_SEPARATOR: usize = 64;

/// The `playerlist` expansion.
#[derive(Debug, Default)]
pub struct PlayerList;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortKey {
    Name,
    Ping,
    Joined,
    Distance,
}

fn parse_sort(text: &str) -> Option<(SortKey, bool)> {
    let lower = text.trim().to_ascii_lowercase();
    let (key, order) = lower.split_once(':').unwrap_or((lower.as_str(), "asc"));
    let desc = match order {
        "asc" => false,
        "desc" => true,
        _ => return None,
    };
    let key = match key {
        "" | "name" => SortKey::Name,
        "ping" => SortKey::Ping,
        "joined" => SortKey::Joined,
        "distance" => SortKey::Distance,
        _ => return None,
    };
    Some((key, desc))
}

fn separator(text: &str) -> String {
    if text.is_empty() {
        return ", ".into();
    }
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('s') => out.push(' '),
            Some('c') => out.push(','),
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn distance(a: &PlayerData, b: &PlayerData) -> Option<f64> {
    let same = match (&a.world, &b.world) {
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        _ => true,
    };
    same.then(|| ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt())
}

/// The online players of a type, unsorted. `None` for an unknown type.
fn select(cx: &Context<'_>, kind: &str) -> Option<Vec<PlayerData>> {
    let all = cx.snapshot().players();
    let viewer = cx.player;
    let (head, arg) = kind.split_once(':').unwrap_or((kind, ""));
    let head = head.trim().to_ascii_lowercase();
    let arg = arg.trim();
    let list = match head.as_str() {
        "" | "online" | "all" => all,
        "others" => all
            .into_iter()
            .filter(|p| Some(p.uuid.to_u128()) != viewer.map(|v| v.to_u128()))
            .collect(),
        "op" => all.into_iter().filter(PlayerData::is_op).collect(),
        "nonop" => all.into_iter().filter(|p| !p.is_op()).collect(),
        "alive" => all.into_iter().filter(|p| p.alive).collect(),
        "world" if !arg.is_empty() => all
            .into_iter()
            .filter(|p| {
                p.world
                    .as_deref()
                    .is_some_and(|w| w.eq_ignore_ascii_case(arg))
            })
            .collect(),
        "dimension" if !arg.is_empty() => all
            .into_iter()
            .filter(|p| {
                p.dimension
                    .as_deref()
                    .is_some_and(|d| d.eq_ignore_ascii_case(arg))
            })
            .collect(),
        "gamemode" if !arg.is_empty() => {
            let want = arg.to_ascii_lowercase();
            all.into_iter()
                .filter(|p| game_mode_name(p.game_mode) == want)
                .collect()
        }
        "nearby" => {
            let radius = arg
                .parse::<f64>()
                .ok()
                .filter(|r| r.is_finite() && *r >= 0.0)?;
            let me = cx.snapshot().player(viewer?)?;
            all.into_iter()
                .filter(|p| {
                    p.uuid.to_u128() != me.uuid.to_u128()
                        && distance(&me, p).is_some_and(|d| d <= radius)
                })
                .collect()
        }
        _ => return None,
    };
    Some(list)
}

fn sort(cx: &Context<'_>, list: &mut [PlayerData], key: SortKey, desc: bool) {
    let me = cx.player.and_then(|u| cx.snapshot().player(u));
    let dist = |p: &PlayerData| me.as_ref().and_then(|m| distance(m, p)).unwrap_or(f64::MAX);
    list.sort_by(|a, b| {
        let primary = match key {
            SortKey::Name => Ordering::Equal,
            SortKey::Ping => a.ping.cmp(&b.ping),
            SortKey::Joined => a.joined_at_ms.cmp(&b.joined_at_ms),
            SortKey::Distance => dist(a).total_cmp(&dist(b)),
        };
        let primary = if desc { primary.reverse() } else { primary };
        let by_name = a.name.to_lowercase().cmp(&b.name.to_lowercase());
        let by_name = if key == SortKey::Name && desc {
            by_name.reverse()
        } else {
            by_name
        };
        primary
            .then(by_name)
            .then(a.name.cmp(&b.name))
            .then(a.uuid.to_u128().cmp(&b.uuid.to_u128()))
    });
}

impl Expansion for PlayerList {
    fn identifier(&self) -> &str {
        "playerlist"
    }

    fn author(&self) -> &str {
        super::AUTHOR
    }

    fn version(&self) -> &str {
        super::VERSION
    }

    fn description(&self) -> &str {
        "Lists, counts and entries of the online players"
    }

    fn placeholders(&self) -> Vec<String> {
        [
            "%playerlist_list,<type>,<separator>,<limit>,<sort>%",
            "%playerlist_amount,<type>%",
            "%playerlist_entry,<type>,<n>,<sort>%",
            "%playerlist_has,<type>,<name>%",
        ]
        .map(String::from)
        .to_vec()
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        if params.len() > 1024 {
            return None;
        }
        let fields: Vec<&str> = params.split(',').collect();
        let field = |i: usize| fields.get(i).copied().unwrap_or("").trim();
        let action = field(0).to_ascii_lowercase();
        let mut list = select(cx, field(1))?;
        match action.as_str() {
            "amount" | "count" => Some(list.len().to_string()),
            "list" => {
                let sep_raw = fields.get(2).copied().unwrap_or("");
                if sep_raw.len() > MAX_SEPARATOR {
                    return None;
                }
                let limit = match field(3) {
                    "" => MAX_LIMIT,
                    n => n.parse::<usize>().ok()?.min(MAX_LIMIT),
                };
                let (key, desc) = parse_sort(field(4))?;
                sort(cx, &mut list, key, desc);
                let names: Vec<&str> = list.iter().take(limit).map(|p| p.name.as_str()).collect();
                Some(names.join(&separator(sep_raw)))
            }
            "entry" | "get" => {
                let n = field(2).parse::<usize>().ok().filter(|n| *n >= 1)?;
                let (key, desc) = parse_sort(field(3))?;
                sort(cx, &mut list, key, desc);
                Some(list.get(n - 1).map(|p| p.name.clone()).unwrap_or_default())
            }
            "has" => {
                let name = field(2);
                if name.is_empty() {
                    return None;
                }
                let found = list.iter().any(|p| p.name.eq_ignore_ascii_case(name));
                Some(cx.bool_text(found))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{add_player, registry, uuid};
    use super::*;
    use crate::engine::Registry;

    fn setup() -> Registry {
        // Steve (1) ping 40, Alex (2) ping 90 are there already.
        let r = registry("");
        add_player(&r, 3, "bob", "world", 10.0, 0.0);
        add_player(&r, 4, "Zed", "world_nether", 0.0, 0.0);
        add_player(&r, 5, "Äpfel", "world", 1.0, 0.0);
        r.snapshot().update_player(uuid(3), |p| {
            p.ping = 10;
            p.op_level = 4;
            p.game_mode = 1;
        });
        r.snapshot().update_player(uuid(1), |p| {
            p.world = Some("world".into());
            p.joined_at_ms = 500;
        });
        r.snapshot().update_player(uuid(4), |p| {
            p.dimension = Some("minecraft:the_nether".into())
        });
        r
    }

    fn run(r: &Registry, text: &str) -> String {
        r.resolve_all(Some(uuid(1)), None, text)
    }

    #[test]
    fn lists_are_sorted_by_name_ignoring_case() {
        let r = setup();
        let all = "Alex, bob, Steve, Zed, Äpfel";
        assert_eq!(run(&r, "%playerlist_list,online%"), all);
        assert_eq!(run(&r, "%playerlist_list%"), all);
        assert_eq!(run(&r, "%playerlist_LIST,ONLINE%"), all);
        assert_eq!(
            run(&r, "%playerlist_list,online,\\c%"),
            "Alex,bob,Steve,Zed,Äpfel"
        );
        assert_eq!(
            run(&r, "%playerlist_list,,\\s|\\s,3,name:desc%"),
            "Äpfel | Zed | Steve"
        );
        assert_eq!(run(&r, "%playerlist_list,online,\\n,2%"), "Alex\nbob");
    }

    #[test]
    fn other_sorts_are_stable() {
        let r = setup();
        // Ping: Zed 0, Äpfel 0 (tie by name), bob 10, Steve 40, Alex 90.
        assert_eq!(
            run(&r, "%playerlist_list,online,;,10,ping%"),
            "Zed;Äpfel;bob;Steve;Alex"
        );
        assert_eq!(
            run(&r, "%playerlist_list,online,;,2,ping:desc%"),
            "Alex;Steve"
        );
        // Joined: ids 3, 4, 5 joined at 3, 4, 5; Steve at 500; Alex at 0.
        assert_eq!(
            run(&r, "%playerlist_list,online,;,10,joined%"),
            "Alex;bob;Zed;Äpfel;Steve"
        );
        // Distance from Steve (0,0,0 in world): Steve 0, Äpfel 1, bob 10, Alex (no world) 0.
        assert_eq!(
            run(&r, "%playerlist_list,online,;,10,distance%"),
            "Alex;Steve;Äpfel;bob;Zed"
        );
        assert_eq!(
            run(&r, "%playerlist_list,online,;,10,bogus%"),
            "%playerlist_list,online,;,10,bogus%"
        );
    }

    #[test]
    fn types_filter() {
        let r = setup();
        assert_eq!(run(&r, "%playerlist_list,others%"), "Alex, bob, Zed, Äpfel");
        assert_eq!(run(&r, "%playerlist_list,op%"), "bob");
        assert_eq!(run(&r, "%playerlist_amount,nonop%"), "4");
        assert_eq!(
            run(&r, "%playerlist_list,world:WORLD%"),
            "bob, Steve, Äpfel"
        );
        assert_eq!(run(&r, "%playerlist_list,world:world_nether%"), "Zed");
        assert_eq!(
            run(&r, "%playerlist_list,dimension:minecraft:the_nether%"),
            "Zed"
        );
        assert_eq!(run(&r, "%playerlist_list,gamemode:creative%"), "bob");
        assert_eq!(run(&r, "%playerlist_amount,alive%"), "5");
        assert_eq!(run(&r, "%playerlist_list,nearby:5%"), "Alex, Äpfel");
        assert_eq!(run(&r, "%playerlist_list,nearby:50%"), "Alex, bob, Äpfel");
        assert_eq!(
            run(&r, "%playerlist_list,world:%"),
            "%playerlist_list,world:%"
        );
        assert_eq!(
            run(&r, "%playerlist_list,nearby:x%"),
            "%playerlist_list,nearby:x%"
        );
        assert_eq!(
            run(&r, "%playerlist_list,nearby:-1%"),
            "%playerlist_list,nearby:-1%"
        );
        assert_eq!(
            run(&r, "%playerlist_list,mystery%"),
            "%playerlist_list,mystery%"
        );
        // Console: nobody is "others"-excluded and "nearby" has no centre.
        assert_eq!(r.resolve_all(None, None, "%playerlist_amount,others%"), "5");
        assert_eq!(
            r.resolve_all(None, None, "%playerlist_list,nearby:5%"),
            "%playerlist_list,nearby:5%"
        );
    }

    #[test]
    fn amount_entry_has() {
        let r = setup();
        assert_eq!(run(&r, "%playerlist_amount,online%"), "5");
        assert_eq!(run(&r, "%playerlist_count%"), "5");
        assert_eq!(run(&r, "%playerlist_entry,online,1%"), "Alex");
        assert_eq!(run(&r, "%playerlist_get,online,5%"), "Äpfel");
        assert_eq!(run(&r, "[%playerlist_entry,online,6%]"), "[]");
        assert_eq!(run(&r, "%playerlist_entry,online,1,name:desc%"), "Äpfel");
        assert_eq!(
            run(&r, "%playerlist_entry,online,0%"),
            "%playerlist_entry,online,0%"
        );
        assert_eq!(
            run(&r, "%playerlist_entry,online,x%"),
            "%playerlist_entry,online,x%"
        );
        assert_eq!(run(&r, "%playerlist_has,online,STEVE%"), "yes");
        assert_eq!(run(&r, "%playerlist_has,world:world_nether,steve%"), "no");
        assert_eq!(
            run(&r, "%playerlist_has,online%"),
            "%playerlist_has,online%"
        );
    }

    #[test]
    fn limits_and_bad_input() {
        let r = setup();
        assert_eq!(run(&r, "%playerlist_list,online,;,0%"), "");
        assert_eq!(
            run(&r, "%playerlist_list,online,;,-1%"),
            "%playerlist_list,online,;,-1%"
        );
        assert_eq!(
            run(&r, "%playerlist_list,online,;,99999999999999999999%"),
            "%playerlist_list,online,;,99999999999999999999%"
        );
        assert_eq!(
            run(&r, "%playerlist_list,online,;,1000000%"),
            "Alex;bob;Steve;Zed;Äpfel"
        );
        let long_sep = "x".repeat(MAX_SEPARATOR + 1);
        let text = format!("%playerlist_list,online,{long_sep}%");
        assert_eq!(run(&r, &text), text);
        assert_eq!(run(&r, "%playerlist_banana%"), "%playerlist_banana%");
        assert_eq!(run(&r, "%playerlist_,,,,,%"), "%playerlist_,,,,,%");
    }

    #[test]
    fn the_limit_caps_big_servers() {
        let r = registry("");
        for n in 0..(MAX_LIMIT as u128 + 50) {
            add_player(&r, 1000 + n, &format!("p{n:04}"), "world", 0.0, 0.0);
        }
        let out = r.resolve_all(None, None, "%playerlist_list,online,;,100000%");
        assert_eq!(out.matches(';').count() + 1, MAX_LIMIT);
        assert_eq!(
            r.resolve_all(None, None, "%playerlist_amount,online%"),
            (MAX_LIMIT + 52).to_string()
        );
    }

    #[test]
    fn separator_escapes() {
        assert_eq!(separator(""), ", ");
        assert_eq!(separator("\\s-\\s"), " - ");
        assert_eq!(separator("\\\\"), "\\");
        assert_eq!(separator("a\\"), "a\\");
        assert_eq!(separator("\\q"), "\\q");
        assert_eq!(separator("日本|"), "日本|");
    }
}
