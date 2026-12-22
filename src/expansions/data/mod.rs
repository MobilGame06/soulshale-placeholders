//! The `data` group: `custom`, `parseother`, `playerlist`, `rel`.
//!
//! * [`custom`]: placeholders defined in `config.toml` (`[[custom.placeholder]]`), see
//!   `docs/ref/data.md`;
//! * [`parseother`]: a placeholder resolved for another online player;
//! * [`playerlist`]: lists, counts and entries of the online players;
//! * [`rel`]: relational placeholders (two players);
//! * [`animation`]: the frame arithmetic shared by `custom` lists and animations. It registers
//!   no namespace of its own (`animation` belongs to the util group).
//!
//! Nothing here calls the server: players come from the snapshot, other namespaces from the
//! registry through [`crate::engine::Context`], so every part is unit tested.

use std::sync::Arc;

use soulshale_plugin::Uuid;

use crate::engine::Expansion;
use crate::settings::Settings;
use crate::snapshot::Snapshot;

#[cfg(test)]
mod edge;

pub mod animation;
pub mod custom;
pub mod parseother;
pub mod playerlist;
pub mod rel;

/// The author shown in `/papi info`.
pub(crate) const AUTHOR: &str = "Soulshale";
/// The version shown in `/papi info`.
pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The expansions of this group. Problems in the `[[custom.placeholder]]` entries are logged
/// and the bad entries skipped; the plugin always starts.
pub fn all(settings: &Settings, _snapshot: &Snapshot) -> Vec<Arc<dyn Expansion>> {
    let (custom, warnings) = custom::Custom::from_settings(settings);
    for warning in warnings {
        soulshale_plugin::warn!("custom: {warning}");
    }
    vec![
        Arc::new(custom),
        Arc::new(parseother::ParseOther),
        Arc::new(playerlist::PlayerList),
        Arc::new(rel::Rel),
    ]
}

/// Reads a UUID in the hyphenated (36 characters) or the plain (32 hex digits) form, in any
/// letter case.
pub fn parse_uuid(text: &str) -> Option<Uuid> {
    let text = text.trim();
    if text.len() != 32 && text.len() != 36 {
        return None;
    }
    let digits: String = text.chars().filter(|c| *c != '-').collect();
    if digits.len() != 32 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    if text.len() == 36 {
        let dashes: Vec<usize> = text.match_indices('-').map(|(i, _)| i).collect();
        if dashes != [8, 13, 18, 23] {
            return None;
        }
    }
    u128::from_str_radix(&digits, 16).ok().map(Uuid::from_u128)
}

#[cfg(test)]
pub(crate) mod testutil {
    use std::sync::Arc;

    use super::*;
    use crate::engine::{Context, Registry};
    use crate::snapshot::PlayerData;

    type FakeFn = Box<dyn Fn(&Context<'_>, &str) -> Option<String> + Send + Sync>;

    /// A closure-backed expansion for tests.
    pub struct Fake {
        pub id: &'static str,
        pub f: FakeFn,
    }

    impl Expansion for Fake {
        fn identifier(&self) -> &str {
            self.id
        }
        fn author(&self) -> &str {
            "test"
        }
        fn version(&self) -> &str {
            "1"
        }
        fn placeholders(&self) -> Vec<String> {
            Vec::new()
        }
        fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
            (self.f)(cx, params)
        }
    }

    pub fn uuid(n: u128) -> Uuid {
        Uuid::from_u128(n)
    }

    pub fn settings(toml_text: &str) -> Settings {
        Settings::load(
            &toml_text
                .parse::<toml::Table>()
                .expect("test config is TOML"),
        )
    }

    /// A registry with the data expansions, a `player` fake (`name`, `ping`, `level`) over the
    /// snapshot, and the players `Steve` (1), `Alex` (2).
    pub fn registry(toml_text: &str) -> Registry {
        let settings = settings(toml_text);
        let snapshot = Snapshot::new();
        let registry = Registry::new(settings.clone(), snapshot.clone());
        registry.set_error_log(Arc::new(|_| {}));
        for e in all(&settings, &snapshot) {
            registry.register(e, "test").unwrap();
        }
        registry
            .register(
                Arc::new(Fake {
                    id: "player",
                    f: Box::new(|cx, p| {
                        let data = cx.snapshot().player(cx.player?)?;
                        match p {
                            "name" => Some(data.name),
                            "ping" => Some(data.ping.to_string()),
                            "level" => Some((data.ping / 10).to_string()),
                            _ => None,
                        }
                    }),
                }),
                "test",
            )
            .unwrap();
        for (n, name, ping) in [(1u128, "Steve", 40), (2, "Alex", 90)] {
            let mut p = PlayerData::new(uuid(n), name, 0);
            p.ping = ping;
            registry.snapshot().upsert_player(p);
        }
        registry
    }

    pub fn add_player(registry: &Registry, n: u128, name: &str, world: &str, x: f64, z: f64) {
        let mut p = PlayerData::new(uuid(n), name, n as i64);
        p.world = Some(world.to_owned());
        p.x = x;
        p.z = z;
        registry.snapshot().upsert_player(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuids_parse_in_every_common_form() {
        let want = 0x0123_4567_89ab_cdef_0123_4567_89ab_cdef_u128;
        for form in [
            "01234567-89ab-cdef-0123-456789abcdef",
            "0123456789abcdef0123456789abcdef",
            "01234567-89AB-CDEF-0123-456789ABCDEF",
            " 0123456789ABCDEF0123456789ABCDEF ",
        ] {
            assert_eq!(parse_uuid(form).map(|u| u.to_u128()), Some(want), "{form}");
        }
        for bad in [
            "",
            "Steve",
            "0123456789abcdef0123456789abcde",
            "0123456789abcdef0123456789abcdefg",
            "0123456-789abc-def0-1234-56789abcdef0",
            "zzzzzzzz-89ab-cdef-0123-456789abcdef",
            "ä123456789abcdef0123456789abcdef",
        ] {
            assert!(parse_uuid(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn group_holds_the_four_namespaces() {
        let ids: Vec<String> = all(&Settings::default(), &Snapshot::new())
            .iter()
            .map(|e| e.identifier().to_owned())
            .collect();
        assert_eq!(ids, ["custom", "parseother", "playerlist", "rel"]);
        assert!(!all(&Settings::default(), &Snapshot::new())[0].persist());
    }
}
