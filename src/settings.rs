//! The plugin's `config.toml`.
//!
//! [`Settings`] is a plain value read once (and again on `/papi reload`) from a
//! [`ConfigSource`]: the SDK's [`soulshale_plugin::Config`] in the server, a TOML table in
//! tests. Every value is clamped to a sane range, so a typo in the file cannot break the plugin.

use serde::Deserialize;

/// The defaults written on the first start.
pub const DEFAULTS: &str = include_str!("../config.toml");

/// Where settings are read from.
pub trait ConfigSource {
    /// A string value.
    fn string(&self, key: &str) -> Option<String>;
    /// An integer value.
    fn int(&self, key: &str) -> Option<i64>;
    /// A boolean value.
    fn bool(&self, key: &str) -> Option<bool>;
    /// Any value as TOML text (tables, arrays).
    fn toml(&self, key: &str) -> Option<String>;
}

impl ConfigSource for soulshale_plugin::Config {
    fn string(&self, key: &str) -> Option<String> {
        soulshale_plugin::Config::string(self, key).ok()
    }

    fn int(&self, key: &str) -> Option<i64> {
        soulshale_plugin::Config::int(self, key).ok()
    }

    fn bool(&self, key: &str) -> Option<bool> {
        soulshale_plugin::Config::bool(self, key).ok()
    }

    fn toml(&self, key: &str) -> Option<String> {
        soulshale_plugin::Config::toml(self, key).ok()
    }
}

impl ConfigSource for toml::Table {
    fn string(&self, key: &str) -> Option<String> {
        self.value(key)?.as_str().map(str::to_owned)
    }

    fn int(&self, key: &str) -> Option<i64> {
        self.value(key)?.as_integer()
    }

    fn bool(&self, key: &str) -> Option<bool> {
        self.value(key)?.as_bool()
    }

    fn toml(&self, key: &str) -> Option<String> {
        let value = self.value(key)?;
        Some(match value {
            toml::Value::Table(table) => table.to_string(),
            other => other.to_string(),
        })
    }
}

trait TableExt {
    fn value(&self, key: &str) -> Option<&toml::Value>;
}

impl TableExt for toml::Table {
    fn value(&self, key: &str) -> Option<&toml::Value> {
        let mut parts = key.split('.');
        let mut current = self.get(parts.next()?)?;
        for part in parts {
            current = current.as_table()?.get(part)?;
        }
        Some(current)
    }
}

/// `[general]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct General {
    /// Log what the plugin does.
    pub debug: bool,
    /// `en` or `de`: the language of command messages when a player's own is unknown.
    pub language: String,
    /// How many levels of nested placeholders are resolved (1 to 16).
    pub max_depth: usize,
    /// Longest output of one resolve in bytes (256 to 1048576).
    pub max_output_chars: usize,
}

/// `[format]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormatSettings {
    /// What `true` prints.
    pub true_text: String,
    /// What `false` prints.
    pub false_text: String,
    /// Pattern of dates, see [`crate::engine::format::date`].
    pub date_format: String,
    /// Minutes added to UTC when a date is printed (-720 to 840).
    pub utc_offset_minutes: i32,
    /// Fractional digits of numbers (0 to 10).
    pub number_decimals: usize,
    /// Whether `/papi parse` and the text API turn `&` codes into colours.
    pub translate_colors: bool,
}

/// `[snapshot]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotSettings {
    /// Ticks between refreshes of the player and server snapshot (1 to 1200).
    pub refresh_ticks: u64,
    /// Extra world names to look up when a world's name is not known yet.
    pub world_names: Vec<String>,
}

/// `[server]`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ServerSettings {
    /// Overrides `%server_version%` when not empty (at most 64 characters, no control
    /// characters).
    pub version_name: String,
}

/// The longest `server.version_name` in characters.
pub const MAX_VERSION_NAME_CHARS: usize = 64;

/// One entry of `[[custom.placeholder]]`.
///
/// The core only reads the identity of an entry; the data agent's `custom` expansion reads the
/// rest from [`CustomDef::rest`] (the entry's other keys, such as `value`, `values`,
/// `conditions`) and may extend this struct.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct CustomDef {
    /// The name inside the `custom` namespace: `%custom_<id>%`.
    pub id: String,
    /// The kind of placeholder: `static`, `list`, `conditional`, `map`, ...
    #[serde(default = "default_kind", rename = "type")]
    pub kind: String,
    /// Every other key of the entry.
    #[serde(flatten)]
    pub rest: toml::Table,
}

fn default_kind() -> String {
    "static".to_owned()
}

/// All settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub general: General,
    pub format: FormatSettings,
    pub snapshot: SnapshotSettings,
    pub server: ServerSettings,
    /// Identifiers of expansions that are switched off (`[expansions] disabled`).
    pub disabled: Vec<String>,
    /// The config-defined placeholders (`[[custom.placeholder]]`).
    pub custom: Vec<CustomDef>,
    /// The `[custom]` section as TOML text, for readers that want more than [`Settings::custom`].
    pub custom_raw: String,
    /// Problems found while reading (bad entries); the caller logs them.
    pub warnings: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            general: General {
                debug: false,
                language: "en".into(),
                max_depth: 4,
                max_output_chars: 65_536,
            },
            format: FormatSettings {
                true_text: "yes".into(),
                false_text: "no".into(),
                date_format: "yyyy-MM-dd HH:mm:ss".into(),
                utc_offset_minutes: 0,
                number_decimals: 2,
                translate_colors: true,
            },
            snapshot: SnapshotSettings {
                refresh_ticks: 20,
                world_names: Vec::new(),
            },
            server: ServerSettings::default(),
            disabled: Vec::new(),
            custom: Vec::new(),
            custom_raw: String::new(),
            warnings: Vec::new(),
        }
    }
}

/// Parses TOML text that holds either a document or a bare value.
fn parse_value(text: &str) -> Option<toml::Value> {
    if let Ok(table) = text.parse::<toml::Table>() {
        return Some(toml::Value::Table(table));
    }
    let wrapped = format!("v = {text}");
    wrapped
        .parse::<toml::Table>()
        .ok()
        .and_then(|mut t| t.remove("v"))
}

fn string_list(value: &toml::Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn clamp_usize(value: Option<i64>, default: usize, min: usize, max: usize) -> usize {
    value
        .and_then(|v| usize::try_from(v).ok())
        .map_or(default, |v| v.clamp(min, max))
}

/// Reads a typed value; a key that is present with the wrong type warns and gives `None`.
fn typed<T>(
    source: &dyn ConfigSource,
    key: &str,
    read: impl Fn(&dyn ConfigSource, &str) -> Option<T>,
    expected: &str,
    warnings: &mut Vec<String>,
) -> Option<T> {
    let value = read(source, key);
    if value.is_none() && source.toml(key).is_some() {
        warnings.push(format!("{key}: expected {expected}, the default is used"));
    }
    value
}

impl Settings {
    /// Reads the settings; missing or invalid values fall back to the defaults.
    pub fn load(source: &dyn ConfigSource) -> Self {
        let mut s = Self::default();
        let mut w = Vec::new();
        let int =
            |k: &str, w: &mut Vec<String>| typed(source, k, |s, k| s.int(k), "a whole number", w);
        let string =
            |k: &str, w: &mut Vec<String>| typed(source, k, |s, k| s.string(k), "a string", w);
        let boolean =
            |k: &str, w: &mut Vec<String>| typed(source, k, |s, k| s.bool(k), "true or false", w);
        s.general.debug = boolean("general.debug", &mut w).unwrap_or(s.general.debug);
        if let Some(language) = string("general.language", &mut w) {
            let language = language.trim().to_ascii_lowercase();
            if language == "en" || language == "de" {
                s.general.language = language;
            } else {
                s.warnings
                    .push(format!("general.language: unknown language \"{language}\""));
            }
        }
        s.general.max_depth = clamp_usize(int("general.max_depth", &mut w), 4, 1, 16);
        s.general.max_output_chars = clamp_usize(
            int("general.max_output_chars", &mut w),
            65_536,
            256,
            1_048_576,
        );

        if let Some(v) = string("format.true_text", &mut w) {
            s.format.true_text = v;
        }
        if let Some(v) = string("format.false_text", &mut w) {
            s.format.false_text = v;
        }
        if let Some(v) = string("format.date_format", &mut w) {
            s.format.date_format = v;
        }
        if let Some(v) = int("format.utc_offset_minutes", &mut w) {
            // UTC-12:00 to UTC+14:00 are the offsets that exist.
            if !(-720..=840).contains(&v) {
                w.push(format!(
                    "format.utc_offset_minutes: {v} is outside -720 to 840, it is clamped"
                ));
            }
            s.format.utc_offset_minutes = i32::try_from(v.clamp(-720, 840)).unwrap_or(0);
        }
        s.format.number_decimals = clamp_usize(int("format.number_decimals", &mut w), 2, 0, 10);
        s.format.translate_colors =
            boolean("format.translate_colors", &mut w).unwrap_or(s.format.translate_colors);

        s.snapshot.refresh_ticks =
            clamp_usize(int("snapshot.refresh_ticks", &mut w), 20, 1, 1200) as u64;
        if let Some(list) = source
            .toml("snapshot.world_names")
            .and_then(|t| parse_value(&t))
            .filter(toml::Value::is_array)
        {
            s.snapshot.world_names = string_list(&list);
        } else if source.toml("snapshot.world_names").is_some() {
            w.push("snapshot.world_names: expected a list of names".into());
        }

        if let Some(name) = string("server.version_name", &mut w) {
            let name = name.trim();
            if name.chars().count() > MAX_VERSION_NAME_CHARS || name.chars().any(char::is_control) {
                w.push(format!(
                    "server.version_name: at most {MAX_VERSION_NAME_CHARS} characters and no control characters, ignored"
                ));
            } else {
                s.server.version_name = name.to_owned();
            }
        }

        if let Some(list) = source
            .toml("expansions.disabled")
            .and_then(|t| parse_value(&t))
            .filter(toml::Value::is_array)
        {
            for id in string_list(&list) {
                let id = id.to_ascii_lowercase();
                if !s.disabled.contains(&id) {
                    s.disabled.push(id);
                }
            }
        } else if source.toml("expansions.disabled").is_some() {
            w.push("expansions.disabled: expected a list of identifiers".into());
        }

        if let Some(text) = source.toml("custom") {
            s.custom_raw = text.clone();
            match parse_value(&text) {
                Some(value) => s.read_custom(&value),
                None => s.warnings.push("custom: not valid TOML".into()),
            }
        }
        w.append(&mut s.warnings);
        s.warnings = w;
        s
    }

    fn read_custom(&mut self, custom: &toml::Value) {
        let Some(entries) = custom.get("placeholder").and_then(toml::Value::as_array) else {
            return;
        };
        let mut seen = std::collections::HashSet::new();
        for (index, entry) in entries.iter().enumerate() {
            match entry.clone().try_into::<CustomDef>() {
                Ok(mut def) => {
                    def.id = def.id.trim().to_ascii_lowercase();
                    def.kind = def.kind.trim().to_ascii_lowercase();
                    if def.id.is_empty() {
                        self.warnings
                            .push(format!("custom.placeholder #{}: empty id", index + 1));
                    } else if !seen.insert(def.id.clone()) {
                        self.warnings.push(format!(
                            "custom.placeholder \"{}\": duplicate id, the first one is used",
                            def.id
                        ));
                    } else {
                        self.custom.push(def);
                    }
                }
                Err(error) => self
                    .warnings
                    .push(format!("custom.placeholder #{}: {error}", index + 1)),
            }
        }
    }

    /// Whether an expansion is switched off in the config.
    pub fn is_disabled(&self, identifier: &str) -> bool {
        self.disabled
            .iter()
            .any(|d| d.eq_ignore_ascii_case(identifier))
    }

    /// The parser options these settings imply.
    pub fn parse_options(&self) -> crate::engine::parse::Options {
        crate::engine::parse::Options {
            max_depth: self.general.max_depth,
            max_len: self.general.max_output_chars,
            escapes: true,
        }
    }

    /// The configured word for a boolean.
    pub fn bool_text(&self, value: bool) -> &str {
        if value {
            &self.format.true_text
        } else {
            &self.format.false_text
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(text: &str) -> Settings {
        Settings::load(&text.parse::<toml::Table>().expect("test config is TOML"))
    }

    #[test]
    fn shipped_defaults_equal_the_built_in_defaults() {
        let from_file = load(DEFAULTS);
        assert_eq!(from_file, Settings::default());
        assert!(from_file.warnings.is_empty());
    }

    #[test]
    fn server_version_name_override_is_validated() {
        assert_eq!(
            load("[server]\nversion_name = \" 1.2.3 \"")
                .server
                .version_name,
            "1.2.3"
        );
        for bad in ["x".repeat(65), "a\\nb".to_owned(), "a\\u0007b".to_owned()] {
            let s = load(&format!("[server]\nversion_name = \"{bad}\""));
            assert_eq!(s.server.version_name, "", "{bad}");
            assert_eq!(s.warnings.len(), 1, "{bad}");
        }
        assert_eq!(load("[server]\nversion_name = \"\"").warnings.len(), 0);
        assert_eq!(
            load(&format!("[server]\nversion_name = \"{}\"", "x".repeat(64)))
                .warnings
                .len(),
            0
        );
    }

    #[test]
    fn empty_config_gives_defaults() {
        assert_eq!(load(""), Settings::default());
    }

    #[test]
    fn values_are_read() {
        let s = load(
            r#"
            [general]
            debug = true
            language = "DE"
            max_depth = 6
            max_output_chars = 1000
            [format]
            true_text = "on"
            false_text = "off"
            date_format = "dd.MM.yyyy"
            utc_offset_minutes = 120
            number_decimals = 0
            translate_colors = false
            [snapshot]
            refresh_ticks = 5
            world_names = ["lobby", " ", "arena"]
            [expansions]
            disabled = ["Math", "random"]
            "#,
        );
        assert!(s.general.debug);
        assert_eq!(s.general.language, "de");
        assert_eq!(s.general.max_depth, 6);
        assert_eq!(s.general.max_output_chars, 1000);
        assert_eq!(s.format.true_text, "on");
        assert_eq!(s.format.date_format, "dd.MM.yyyy");
        assert_eq!(s.format.utc_offset_minutes, 120);
        assert_eq!(s.format.number_decimals, 0);
        assert!(!s.format.translate_colors);
        assert_eq!(s.snapshot.refresh_ticks, 5);
        assert_eq!(s.snapshot.world_names, ["lobby", "arena"]);
        assert_eq!(s.disabled, ["math", "random"]);
        assert!(s.is_disabled("MATH"));
        assert!(!s.is_disabled("player"));
    }

    #[test]
    fn values_are_clamped() {
        let s = load(
            r#"
            [general]
            max_depth = 1000
            max_output_chars = 1
            [format]
            utc_offset_minutes = 99999
            number_decimals = 99
            [snapshot]
            refresh_ticks = 0
            "#,
        );
        assert_eq!(s.general.max_depth, 16);
        assert_eq!(s.general.max_output_chars, 256);
        assert_eq!(s.format.utc_offset_minutes, 840);
        assert_eq!(s.format.number_decimals, 10);
        assert_eq!(s.snapshot.refresh_ticks, 1);
        let s = load("[general]\nmax_depth = -3");
        assert_eq!(s.general.max_depth, 4);
    }

    #[test]
    fn unknown_language_warns_and_keeps_default() {
        let s = load("[general]\nlanguage = \"fr\"");
        assert_eq!(s.general.language, "en");
        assert_eq!(s.warnings.len(), 1);
    }

    #[test]
    fn custom_placeholders_are_read() {
        let s = load(
            r#"
            [[custom.placeholder]]
            id = "Motto"
            value = "Be kind"

            [[custom.placeholder]]
            id = "rank"
            type = "map"
            source = "player_name"
            [custom.placeholder.map]
            Steve = "Admin"
            "#,
        );
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        assert_eq!(s.custom.len(), 2);
        assert_eq!(s.custom[0].id, "motto");
        assert_eq!(s.custom[0].kind, "static");
        assert_eq!(s.custom[0].rest["value"].as_str(), Some("Be kind"));
        assert_eq!(s.custom[1].kind, "map");
        assert!(s.custom[1].rest["map"].is_table());
        assert!(!s.custom_raw.is_empty());
    }

    #[test]
    fn bad_custom_entries_warn_and_are_skipped() {
        let s = load(
            r#"
            [[custom.placeholder]]
            value = "no id"
            [[custom.placeholder]]
            id = " "
            [[custom.placeholder]]
            id = "a"
            [[custom.placeholder]]
            id = "A"
            "#,
        );
        assert_eq!(s.custom.len(), 1);
        assert_eq!(s.warnings.len(), 3);
    }

    #[test]
    fn parse_value_accepts_documents_and_bare_values() {
        assert!(parse_value("a = 1").is_some_and(|v| v.is_table()));
        assert!(parse_value("[\"a\", \"b\"]").is_some_and(|v| v.is_array()));
        assert!(parse_value("{ x = 1 }").is_some_and(|v| v.is_table()));
        assert!(parse_value("= = =").is_none());
    }

    #[test]
    fn bool_text_uses_the_format_words() {
        let s = load("[format]\ntrue_text = \"Y\"\nfalse_text = \"N\"");
        assert_eq!(s.bool_text(true), "Y");
        assert_eq!(s.bool_text(false), "N");
    }

    #[test]
    fn parse_options_follow_the_general_section() {
        let s = load("[general]\nmax_depth = 3\nmax_output_chars = 512");
        let options = s.parse_options();
        assert_eq!((options.max_depth, options.max_len), (3, 512));
    }

    #[test]
    fn wrong_types_fall_back_to_defaults_with_warnings() {
        let s = load(
            r#"
            [general]
            debug = "yes"
            language = 5
            max_depth = "deep"
            max_output_chars = 1.5
            [format]
            true_text = true
            utc_offset_minutes = "1"
            number_decimals = [1]
            translate_colors = 1
            [snapshot]
            refresh_ticks = false
            world_names = "lobby"
            [expansions]
            disabled = 3
            "#,
        );
        let expected = Settings {
            warnings: s.warnings.clone(),
            ..Settings::default()
        };
        assert_eq!(s, expected);
        assert_eq!(s.warnings.len(), 11, "{:?}", s.warnings);
    }

    #[test]
    fn extreme_numbers_are_clamped_and_offsets_stop_at_the_real_range() {
        let s = load(
            "[general]\nmax_depth = 1000000\nmax_output_chars = 9223372036854775807\n\
             [format]\nutc_offset_minutes = -9223372036854775808\nnumber_decimals = -1\n\
             [snapshot]\nrefresh_ticks = 9223372036854775807",
        );
        assert_eq!(s.general.max_depth, 16);
        assert_eq!(s.general.max_output_chars, 1_048_576);
        assert_eq!(s.format.utc_offset_minutes, -720);
        assert_eq!(s.format.number_decimals, 2);
        assert_eq!(s.snapshot.refresh_ticks, 1200);
        assert_eq!(
            load("[format]\nutc_offset_minutes = 841")
                .format
                .utc_offset_minutes,
            840
        );
        assert_eq!(load("[format]\nutc_offset_minutes = 840").warnings.len(), 0);
    }

    #[test]
    fn empty_words_unknown_keys_and_duplicate_disabled_entries_are_fine() {
        let s = load(
            "[format]\ntrue_text = \"\"\nfalse_text = \"\"\ndate_format = \"\"\nnope = 1\n\
             [nothing]\nx = 1\n[expansions]\ndisabled = [\"Math\", \"math\", \"\", 5, \"math\"]",
        );
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        assert_eq!((s.bool_text(true), s.bool_text(false)), ("", ""));
        assert_eq!(s.disabled, ["math"]);
    }
}
