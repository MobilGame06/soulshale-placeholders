//! Flattens a JSON text component (what the SDK returns for names and the MOTD) into plain text
//! and into legacy `&` text.
//!
//! The SDK hands out [`soulshale_plugin::Text`], which is plain text or a JSON component such
//! as `{"text":"Hi","color":"gold","extra":[{"text":"!","bold":true}]}`. Placeholders print
//! text, so this module reads the component with `serde_json` and writes:
//!
//! * the words only ([`Flat::plain`]);
//! * the words with `&` codes ([`Flat::formatted`]): `&a` for a named colour, `&#rrggbb` for a
//!   hex colour, `&l &o &n &m &k` for bold, italic, underline, strikethrough and obfuscated, `&r`
//!   before a style that drops a colour or decoration. [`crate::engine::format`] turns the
//!   codes into what a client shows.
//!
//! Translated, scoreboard, selector and NBT components contribute nothing (they need the
//! server). Input and output are bounded: nesting stops at [`MAX_DEPTH`], output at
//! [`MAX_CHARS`] characters. Anything that is not a valid component is taken as plain text.

use serde_json::Value;

/// The deepest `extra` nesting that is read; deeper parts are dropped.
pub const MAX_DEPTH: usize = 32;
/// The most characters of plain text kept.
pub const MAX_CHARS: usize = 4096;

/// The two renderings of one component.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Flat {
    /// The words, no codes.
    pub plain: String,
    /// The words with `&` codes.
    pub formatted: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Style {
    /// `a`..`f`, `0`..`9` or `#rrggbb`.
    color: Option<String>,
    bold: bool,
    italic: bool,
    underlined: bool,
    strikethrough: bool,
    obfuscated: bool,
}

impl Style {
    fn inherit(&self, node: &serde_json::Map<String, Value>) -> Style {
        let mut s = self.clone();
        if let Some(c) = node.get("color").and_then(Value::as_str) {
            s.color = color_code(c);
        }
        for (key, slot) in [
            ("bold", &mut s.bold),
            ("italic", &mut s.italic),
            ("underlined", &mut s.underlined),
            ("strikethrough", &mut s.strikethrough),
            ("obfuscated", &mut s.obfuscated),
        ] {
            if let Some(b) = node.get(key).and_then(Value::as_bool) {
                *slot = b;
            }
        }
        s
    }

    /// The codes that switch from `old` to `self`.
    fn codes_after(&self, old: &Style) -> String {
        if self == old {
            return String::new();
        }
        // A colour code resets the decorations in a legacy text, and a decoration cannot be
        // turned off alone: any drop needs a reset first, then everything is written again.
        let dropped = (old.bold && !self.bold)
            || (old.italic && !self.italic)
            || (old.underlined && !self.underlined)
            || (old.strikethrough && !self.strikethrough)
            || (old.obfuscated && !self.obfuscated)
            || (old.color.is_some() && self.color.is_none());
        let mut out = String::new();
        let base = if dropped {
            out.push_str("&r");
            Style::default()
        } else {
            old.clone()
        };
        if self.color != base.color
            && let Some(c) = &self.color
        {
            out.push('&');
            out.push_str(c);
        }
        // Setting a colour resets decorations that were on, so they are written again.
        let color_changed = self.color != base.color;
        for (on, was, code) in [
            (self.bold, base.bold, 'l'),
            (self.italic, base.italic, 'o'),
            (self.underlined, base.underlined, 'n'),
            (self.strikethrough, base.strikethrough, 'm'),
            (self.obfuscated, base.obfuscated, 'k'),
        ] {
            if on && (!was || color_changed) {
                out.push('&');
                out.push(code);
            }
        }
        out
    }
}

/// The `&` code (without the `&`) of a component colour: a name or `#rrggbb`.
fn color_code(name: &str) -> Option<String> {
    let code = match name {
        "black" => "0",
        "dark_blue" => "1",
        "dark_green" => "2",
        "dark_aqua" => "3",
        "dark_red" => "4",
        "dark_purple" => "5",
        "gold" => "6",
        "gray" => "7",
        "dark_gray" => "8",
        "blue" => "9",
        "green" => "a",
        "aqua" => "b",
        "red" => "c",
        "light_purple" => "d",
        "yellow" => "e",
        "white" => "f",
        hex if hex.len() == 7
            && hex.starts_with('#')
            && hex[1..].bytes().all(|b| b.is_ascii_hexdigit()) =>
        {
            return Some(hex.to_ascii_lowercase());
        }
        _ => return None,
    };
    Some(code.to_owned())
}

/// A literal `&` that a code character follows (or that ends the segment, where a code of the
/// next segment follows) is doubled: `&&` is a literal `&` in [`crate::engine::format::colorize`].
fn escape_ampersands(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (i, &c) in chars.iter().enumerate() {
        out.push(c);
        if c == '&' {
            let next = chars.get(i + 1);
            let code = next.is_none_or(|&n| is_code_char(n));
            if code {
                out.push('&');
            }
        }
    }
    out
}

struct Writer {
    plain: String,
    formatted: String,
    chars: usize,
    current: Style,
    /// The last segment ended with a literal `&` that was doubled in case a code follows.
    doubled_tail: bool,
}

/// Whether `c` is a character that makes a preceding `&` a colour or format code.
fn is_code_char(c: char) -> bool {
    matches!(c, '0'..='9' | 'a'..='f' | 'A'..='F' | 'k'..='o' | 'K'..='O' | 'r' | 'R' | 'x' | 'X')
}

impl Writer {
    fn push(&mut self, text: &str, style: &Style) {
        if text.is_empty() || self.chars >= MAX_CHARS {
            return;
        }
        let room = MAX_CHARS - self.chars;
        let text: String = text.chars().take(room).collect();
        self.chars += text.chars().count();
        let codes = style.codes_after(&self.current);
        if self.doubled_tail {
            // The doubled `&` of the last segment is only needed when a code follows it.
            if codes.is_empty() && !text.chars().next().is_some_and(is_code_char) {
                self.formatted.pop();
            }
            self.doubled_tail = false;
        }
        self.formatted.push_str(&codes);
        self.current = style.clone();
        self.plain.push_str(&text);
        self.formatted.push_str(&escape_ampersands(&text));
        self.doubled_tail = text.ends_with('&');
    }

    fn walk(&mut self, value: &Value, parent: &Style, depth: usize) {
        if depth > MAX_DEPTH || self.chars >= MAX_CHARS {
            return;
        }
        match value {
            Value::String(s) => self.push(s, parent),
            Value::Array(items) => {
                // The first element is the parent of the others.
                let mut iter = items.iter();
                let Some(first) = iter.next() else { return };
                let style = match first {
                    Value::Object(o) => parent.inherit(o),
                    _ => parent.clone(),
                };
                self.walk(first, parent, depth + 1);
                for item in iter {
                    self.walk(item, &style, depth + 1);
                }
            }
            Value::Object(node) => {
                let style = parent.inherit(node);
                if let Some(text) = node.get("text").and_then(Value::as_str) {
                    self.push(text, &style);
                }
                if let Some(Value::Array(extra)) = node.get("extra") {
                    for child in extra {
                        self.walk(child, &style, depth + 1);
                    }
                }
            }
            Value::Number(n) => self.push(&n.to_string(), parent),
            Value::Bool(b) => self.push(&b.to_string(), parent),
            Value::Null => {}
        }
    }
}

/// Flattens a JSON component. Invalid JSON is returned as plain text unchanged (with `&`
/// protected in the formatted text).
pub fn flatten_json(json: &str) -> Flat {
    let mut w = Writer {
        plain: String::new(),
        formatted: String::new(),
        chars: 0,
        current: Style::default(),
        doubled_tail: false,
    };
    match serde_json::from_str::<Value>(json) {
        Ok(value) => w.walk(&value, &Style::default(), 0),
        Err(_) => w.push(json, &Style::default()),
    }
    if w.doubled_tail {
        // Nothing follows the last `&`, so it is not doubled.
        w.formatted.pop();
    }
    Flat {
        plain: w.plain,
        formatted: w.formatted,
    }
}

/// Flattens an SDK text: JSON is read as a component, anything else is plain words.
pub fn flatten(text: &soulshale_plugin::Text) -> Flat {
    if text.is_json() {
        flatten_json(text.as_str())
    } else {
        flatten_json(&Value::String(text.as_str().to_owned()).to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(json: &str) -> (String, String) {
        let flat = flatten_json(json);
        (flat.plain, flat.formatted)
    }

    #[test]
    fn plain_string_and_text_object() {
        assert_eq!(f(r#""Steve""#), ("Steve".into(), "Steve".into()));
        assert_eq!(f(r#"{"text":"Steve"}"#), ("Steve".into(), "Steve".into()));
        assert_eq!(f(r#"{"text":""}"#), (String::new(), String::new()));
    }

    #[test]
    fn named_and_hex_colors() {
        assert_eq!(
            f(r#"{"text":"Hi","color":"gold"}"#),
            ("Hi".into(), "&6Hi".into())
        );
        assert_eq!(
            f(r##"{"text":"Hi","color":"#FF8800"}"##),
            ("Hi".into(), "&#ff8800Hi".into())
        );
        // An unknown colour is ignored.
        assert_eq!(f(r#"{"text":"Hi","color":"nope"}"#).1, "Hi");
        assert_eq!(f(r##"{"text":"Hi","color":"#12345"}"##).1, "Hi");
        assert_eq!(f(r##"{"text":"Hi","color":"#12345g"}"##).1, "Hi");
    }

    #[test]
    fn decorations_and_extra_inherit() {
        let (plain, formatted) = f(
            r#"{"text":"A","color":"red","bold":true,"extra":[{"text":"B"},{"text":"C","bold":false}]}"#,
        );
        assert_eq!(plain, "ABC");
        // B inherits red and bold; C drops bold, which needs a reset and the colour again.
        assert_eq!(formatted, "&c&lAB&r&cC");
    }

    #[test]
    fn style_change_without_a_drop_adds_codes_only() {
        let (_, formatted) =
            f(r#"{"text":"A","color":"red","extra":[{"text":"B","italic":true}]}"#);
        assert_eq!(formatted, "&cA&oB");
        let (_, formatted) =
            f(r#"{"text":"A","color":"red","extra":[{"text":"B","color":"blue"}]}"#);
        assert_eq!(formatted, "&cA&9B");
    }

    #[test]
    fn colour_change_rewrites_decorations() {
        let (_, formatted) =
            f(r#"{"text":"A","color":"red","bold":true,"extra":[{"text":"B","color":"blue"}]}"#);
        assert_eq!(formatted, "&c&lA&9&lB");
    }

    #[test]
    fn array_root_first_element_is_the_parent() {
        let (plain, formatted) = f(r#"[{"text":"A","color":"green"},{"text":"B"}," C"]"#);
        assert_eq!(plain, "AB C");
        assert_eq!(formatted, "&aAB C");
    }

    #[test]
    fn ampersand_in_the_words_is_escaped_in_formatted() {
        let (plain, formatted) = f(r#"{"text":"R&B"}"#);
        assert_eq!(plain, "R&B");
        assert_eq!(formatted, "R&&B");
    }

    #[test]
    fn newline_and_unicode_survive() {
        let (plain, _) = f(r#"{"text":"a\nb \u00fc"}"#);
        assert_eq!(plain, "a\nb \u{fc}");
    }

    #[test]
    fn translated_and_odd_nodes_contribute_nothing() {
        assert_eq!(f(r#"{"translate":"chat.type.text"}"#).0, "");
        assert_eq!(f("null").0, "");
        assert_eq!(f("[]").0, "");
        assert_eq!(f("{}").0, "");
        assert_eq!(f("12").0, "12");
        assert_eq!(f("true").0, "true");
        assert_eq!(f(r#"{"text":5}"#).0, "");
    }

    #[test]
    fn invalid_json_is_plain_text() {
        assert_eq!(f("{broken"), ("{broken".into(), "{broken".into()));
        assert_eq!(f(""), (String::new(), String::new()));
        assert_eq!(f("a & b").1, "a & b");
        assert_eq!(f("a &").1, "a &");
    }

    #[test]
    fn nesting_is_bounded() {
        let mut json = String::from(r#"{"text":"x"}"#);
        for _ in 0..200 {
            json = format!(r#"{{"text":"","extra":[{json}]}}"#);
        }
        // serde_json refuses nesting that deep: the whole text is then plain text, bounded.
        let flat = flatten_json(&json);
        assert!(flat.plain.chars().count() <= MAX_CHARS);
        let mut json = String::from(r#"{"text":"deep"}"#);
        for _ in 0..40 {
            json = format!(r#"{{"text":"","extra":[{json}]}}"#);
        }
        assert_eq!(flatten_json(&json).plain, "");
        let mut json = String::from(r#"{"text":"deep"}"#);
        for _ in 0..10 {
            json = format!(r#"{{"text":"","extra":[{json}]}}"#);
        }
        assert_eq!(flatten_json(&json).plain, "deep");
    }

    #[test]
    fn output_is_bounded() {
        let long = "x".repeat(MAX_CHARS * 3);
        let flat = flatten_json(&format!(r#"{{"text":"{long}"}}"#));
        assert_eq!(flat.plain.chars().count(), MAX_CHARS);
        let parts: Vec<String> = (0..MAX_CHARS + 10)
            .map(|_| r#"{"text":"ab"}"#.to_owned())
            .collect();
        let flat = flatten_json(&format!("[{}]", parts.join(",")));
        assert_eq!(flat.plain.chars().count(), MAX_CHARS);
    }

    #[test]
    fn a_trailing_ampersand_is_doubled_only_before_a_code() {
        // Nothing follows: not doubled.
        assert_eq!(f(r#""Tom &""#).1, "Tom &");
        // Plain text follows: not doubled.
        assert_eq!(f(r#"["A&",{"text":"!"}]"#).1, "A&!");
        // A colour code follows: doubled so that the `&` stays a letter.
        assert_eq!(
            f(r##"[{"text":"A&"},{"text":"B","color":"red"}]"##).1,
            "A&&&cB"
        );
        // A code character starts the next segment: doubled.
        assert_eq!(f(r#"["A&",{"text":"b"}]"#).1, "A&&b");
    }

    #[test]
    fn sdk_texts() {
        use soulshale_plugin::Text;
        assert_eq!(flatten(&Text::plain("Alex")).plain, "Alex");
        assert_eq!(flatten(&Text::plain("A&B")).formatted, "A&&B");
        assert_eq!(
            flatten(&Text::json(r#"{"text":"Alex","color":"aqua"}"#)).formatted,
            "&bAlex"
        );
        assert_eq!(flatten(&Text::default()).plain, "");
    }
}
