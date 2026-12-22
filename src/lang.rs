//! Messages in the sender's language.
//!
//! English is the default; German is used for clients whose locale starts with `de`. The
//! console (and a player whose locale is not known yet) gets the language of the setting
//! `general.language`.
//!
//! Every message is a MiniMessage template with `{0}`, `{1}`, ... placeholders. Arguments are
//! escaped exactly once before they are filled in (`<` and `\`), so a player name, an
//! expansion description or a placeholder can never inject tags. The small plain words
//! ([`word`]) are NOT escaped: they are only ever used as arguments of another message, which
//! escapes them once. A template that starts with `~` is printed without the `[Placeholders]`
//! prefix (list lines, headers and the small plain words).
//!
//! Text that came out of a placeholder is never put through MiniMessage at all: the commands
//! send it with [`soulshale_plugin::Text::plain`] or `Text::legacy_section`.

use soulshale_plugin::Text;

/// A language the plugin speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    De,
}

impl Lang {
    /// The language for a client locale such as `de_de` or `en_us`.
    pub fn from_locale(locale: &str) -> Self {
        if locale.to_ascii_lowercase().starts_with("de") {
            Self::De
        } else {
            Self::En
        }
    }

    /// The language for a config value (`en` or `de`).
    pub fn from_code(code: &str) -> Self {
        Self::from_locale(code)
    }
}

/// The colored prefix of every chat message.
const PREFIX: &str = "<dark_gray>[<aqua>Placeholders<dark_gray>] <gray>";

/// Defines [`Msg`] with its English and German template side by side, so a message without
/// both languages does not compile.
macro_rules! messages {
    ($($name:ident { $en:expr, $de:expr $(,)? })*) => {
        /// Everything the commands say.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Msg {
            $($name,)*
        }

        impl Msg {
            /// Every message, for tests.
            #[cfg(test)]
            pub const ALL: &'static [Msg] = &[$(Msg::$name,)*];

            /// The MiniMessage template of the message in a language.
            const fn template(self, lang: Lang) -> &'static str {
                match self {
                    $(Msg::$name => match lang {
                        Lang::En => $en,
                        Lang::De => $de,
                    },)*
                }
            }
        }
    };
}

messages! {
    // Errors and bad input.
    Error { "<red>{0}", "<red>{0}" }
    UnknownExpansion {
        "<red>No expansion with the identifier <white>{0}<red> is registered.",
        "<red>Keine Erweiterung mit dem Bezeichner <white>{0}<red> ist registriert.",
    }
    PlayerNotOnline {
        "<red>The player <white>{0}<red> is not online.",
        "<red>Der Spieler <white>{0}<red> ist nicht online.",
    }
    MeNeedsPlayer {
        "<red><white>me<red> means the sender, which is not a player here. Use a player name or <white>--null<red>.",
        "<red><white>me<red> steht für den Absender, der hier kein Spieler ist. Nutze einen Spielernamen oder <white>--null<red>.",
    }
    MissingTarget {
        "<red>Name a player, <white>me<red> or <white>--null<red> first.",
        "<red>Nenne zuerst einen Spieler, <white>me<red> oder <white>--null<red>.",
    }
    MissingText {
        "<red>There is no text to parse. Put it after the player.",
        "<red>Es gibt keinen Text zum Auswerten. Schreibe ihn hinter den Spieler.",
    }
    ApiDown {
        "<red>The placeholder registry is not available.",
        "<red>Die Platzhalter-Registry ist nicht verfügbar.",
    }

    // Small plain words used inside other messages.
    OnWord { "~on", "~an" }
    OffWord { "~off", "~aus" }
    YesWord { "~yes", "~ja" }
    NoWord { "~no", "~nein" }
    NoneWord { "~none", "~keine" }
    EnabledWord { "~enabled", "~aktiv" }
    DisabledWord { "~disabled", "~aus" }
    NullWord { "~no player (--null)", "~kein Spieler (--null)" }
    LabelAuthor { "~Author", "~Autor" }
    LabelVersion { "~Version", "~Version" }
    LabelDescription { "~Description", "~Beschreibung" }
    LabelOwner { "~Owner", "~Besitzer" }
    LabelPersist { "~Persistent", "~Dauerhaft" }
    LabelState { "~State", "~Zustand" }
    LabelExpansions { "~Expansions", "~Erweiterungen" }
    LabelProviders { "~Other providers", "~Andere Anbieter" }
    LabelDebug { "~Debug", "~Debug" }
    LabelLanguage { "~Language", "~Sprache" }
    LabelColors { "~Colors in /papi parse", "~Farben in /papi parse" }
    LabelDepth { "~Maximum depth", "~Maximale Tiefe" }
    LabelRefresh { "~Refresh (ticks)", "~Aktualisierung (Ticks)" }
    LabelDisabled { "~Disabled in config", "~In der Config deaktiviert" }

    // Information.
    Field { "~<gray>{0}: <white>{1}", "~<gray>{0}: <white>{1}" }
    VersionLine {
        "<gray>Soulshale Placeholders <white>{0}<gray> with <white>{1}<gray> active expansion(s). Type <white>/papi help<gray> for the commands.",
        "<gray>Soulshale Placeholders <white>{0}<gray> mit <white>{1}<gray> aktiven Erweiterung(en). Mit <white>/papi help<gray> siehst du die Befehle.",
    }
    More { "~<gray>... and {0} more", "~<gray>... und {0} weitere" }

    // /papi list.
    ListHeader {
        "~<gold>--- {0} expansion(s) here, {1} from other plugins ---",
        "~<gold>--- {0} Erweiterung(en) hier, {1} von anderen Plugins ---",
    }
    ListOurs {
        "~<green>{0}<gray> v{1} ({2}, {3})",
        "~<green>{0}<gray> v{1} ({2}, {3})",
    }
    ListOther {
        "~<yellow>{0}<gray> (plugin {1})",
        "~<yellow>{0}<gray> (Plugin {1})",
    }
    ListEmpty { "<yellow>No placeholder namespace is registered.", "<yellow>Es ist kein Platzhalter-Namensraum registriert." }

    // /papi info.
    InfoHeader { "~<gold>--- Expansion {0} ---", "~<gold>--- Erweiterung {0} ---" }
    InfoPlaceholdersHead { "~<gray>Placeholders ({0}):", "~<gray>Platzhalter ({0}):" }
    InfoPlaceholder { "~<gray> - <white>{0}", "~<gray> - <white>{0}" }

    // Parsing.
    ParseHeader { "<gray>Result for <white>{0}<gray>:", "<gray>Ergebnis für <white>{0}<gray>:" }
    ParseRelHeader {
        "<gray>Result for <white>{0}<gray> and <white>{1}<gray>:",
        "<gray>Ergebnis für <white>{0}<gray> und <white>{1}<gray>:",
    }
    ParseTruncated {
        "<yellow>The result was cut after {0} characters.",
        "<yellow>Das Ergebnis wurde nach {0} Zeichen gekürzt.",
    }
    Broadcast { "<green>Sent to {0} player(s).", "<green>An {0} Spieler gesendet." }

    // Management.
    ReloadDone {
        "<green>Reloaded: <white>{0}<green> expansion(s) registered.",
        "<green>Neu geladen: <white>{0}<green> Erweiterung(en) registriert.",
    }
    ReloadWarning { "~<yellow> - {0}", "~<yellow> - {0}" }
    ReloadWarningHead { "<yellow>{0} warning(s):", "<yellow>{0} Warnung(en):" }
    Enabled {
        "<green>Enabled <white>{0}<green> until the next reload or restart.",
        "<green><white>{0}<green> aktiviert bis zum nächsten Reload oder Neustart.",
    }
    Disabled {
        "<green>Disabled <white>{0}<green> until the next reload or restart. To keep it off, list it under <white>[expansions] disabled<green> in the config.",
        "<green><white>{0}<green> deaktiviert bis zum nächsten Reload oder Neustart. Für dauerhaft trage es in der Config unter <white>[expansions] disabled<green> ein.",
    }
    Unregistered {
        "<green>Removed <white>{0}<green> until the next reload or restart.",
        "<green><white>{0}<green> entfernt bis zum nächsten Reload oder Neustart.",
    }
    DebugState { "<gray>Debug is <white>{0}<gray> until the next reload.", "<gray>Debug ist <white>{0}<gray> bis zum nächsten Reload." }

    // Dump.
    DumpHeader { "~<gold>--- Soulshale Placeholders dump (nothing is uploaded) ---", "~<gold>--- Soulshale-Placeholders-Dump (es wird nichts hochgeladen) ---" }

    // Help.
    HelpHeader { "~<gold>--- Placeholders commands <gray>(page {0}/{1})<gold> ---", "~<gold>--- Placeholders-Befehle <gray>(Seite {0}/{1})<gold> ---" }
    HelpLine { "~<aqua>{0}<gray> - {1}", "~<aqua>{0}<gray> - {1}" }
    HelpNone {
        "<red>You have no permission for any /papi command.",
        "<red>Du hast für keinen /papi-Befehl eine Berechtigung.",
    }
}

/// Escapes text so MiniMessage prints it literally. The backslash is escaped too: otherwise
/// the input `\<click:...>` would become `\\<click:...>`, an escaped backslash followed by a
/// live tag. A `§` is dropped (Text::mini shows a whole message as raw markup when it sees a
/// legacy code, so one `§a` in a name would print every tag of the line) and control characters
/// become `?`, so an echoed argument cannot start a new chat line.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '<' => out.push_str("\\<"),
            '\u{a7}' => {}
            c if c.is_control() => out.push('?'),
            c => out.push(c),
        }
    }
    out
}

/// Replaces `{0}`, `{1}`, ... in a template in one pass: text inside an argument is never
/// treated as a placeholder. Unknown placeholders stay as they are.
pub fn fill(template: &str, args: &[&str]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let replacement = after.find('}').and_then(|close| {
            let digits = &after[..close];
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let index: usize = digits.parse().ok()?;
            Some((args.get(index)?, close))
        });
        match replacement {
            Some((arg, close)) => {
                out.push_str(arg);
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A message as MiniMessage markup: arguments escaped, prefix added unless the template opts
/// out with `~`.
pub fn render(lang: Lang, msg: Msg, args: &[&str]) -> String {
    let template = msg.template(lang);
    let escaped: Vec<String> = args.iter().map(|a| escape(a)).collect();
    let refs: Vec<&str> = escaped.iter().map(String::as_str).collect();
    match template.strip_prefix('~') {
        Some(plain) => fill(plain, &refs),
        None => format!("{PREFIX}{}", fill(template, &refs)),
    }
}

/// A message as chat text.
pub fn text(lang: Lang, msg: Msg, args: &[&str]) -> Text {
    Text::mini(&render(lang, msg, args))
}

/// A small message as a plain string (for words used inside other messages). Nothing is
/// escaped and no prefix is added: the message that receives the word escapes it as one of its
/// arguments, so escaping here as well would double every backslash.
pub fn word(lang: Lang, msg: Msg, args: &[&str]) -> String {
    let template = msg.template(lang);
    fill(template.strip_prefix('~').unwrap_or(template), args)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placeholders(template: &str) -> Vec<usize> {
        let mut found: Vec<usize> = Vec::new();
        let mut rest = template;
        while let Some(open) = rest.find('{') {
            let after = &rest[open + 1..];
            if let Some(close) = after.find('}')
                && let Ok(n) = after[..close].parse::<usize>()
            {
                found.push(n);
            }
            rest = after;
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    #[test]
    fn picks_the_language_from_the_locale() {
        assert_eq!(Lang::from_locale("de_DE"), Lang::De);
        assert_eq!(Lang::from_locale("en_us"), Lang::En);
        assert_eq!(Lang::from_code("de"), Lang::De);
        assert_eq!(Lang::from_code(""), Lang::En);
    }

    #[test]
    fn fills_placeholders_in_one_pass() {
        assert_eq!(fill("a {0} b {1} {0}", &["x", "y"]), "a x b y x");
        assert_eq!(fill("{0}", &["{1}", "no"]), "{1}");
        assert_eq!(fill("{2} {x} {", &["a"]), "{2} {x} {");
        assert_eq!(fill("{0}{1}", &["{1}", "{0}"]), "{1}{0}");
    }

    #[test]
    fn every_message_has_matching_placeholders_in_both_languages() {
        for msg in Msg::ALL {
            let en = msg.template(Lang::En);
            let de = msg.template(Lang::De);
            assert!(!en.is_empty() && !de.is_empty(), "{msg:?}");
            assert_eq!(placeholders(en), placeholders(de), "{msg:?}");
            assert_eq!(en.starts_with('~'), de.starts_with('~'), "{msg:?}");
        }
    }

    #[test]
    fn arguments_cannot_inject_tags() {
        let out = render(Lang::En, Msg::Error, &["<red>boom"]);
        assert!(out.ends_with("\\<red>boom"), "{out}");
        let out = render(Lang::De, Msg::Error, &["\\<click:run_command:x>"]);
        assert!(out.ends_with("\\\\\\<click:run_command:x>"), "{out}");
    }

    #[test]
    fn legacy_codes_and_control_characters_are_neutralised() {
        let out = render(Lang::En, Msg::Error, &["a\u{a7}ab\nc\0d"]);
        assert!(out.ends_with("<red>aab?c?d"), "{out:?}");
    }

    #[test]
    fn an_argument_that_looks_like_a_placeholder_stays_text() {
        let out = render(Lang::En, Msg::Field, &["{1}", "{0}"]);
        assert_eq!(out, "<gray>{1}: <white>{0}");
    }

    #[test]
    fn prefix_is_added_unless_opted_out() {
        assert!(render(Lang::En, Msg::ReloadDone, &["3"]).starts_with(PREFIX));
        assert!(!render(Lang::En, Msg::ListEmpty, &[]).is_empty());
        assert!(!render(Lang::En, Msg::HelpLine, &["/papi", "x"]).starts_with(PREFIX));
    }

    #[test]
    fn words_are_not_escaped_or_prefixed() {
        assert_eq!(word(Lang::En, Msg::OnWord, &[]), "on");
        assert_eq!(word(Lang::De, Msg::OffWord, &[]), "aus");
        assert_eq!(word(Lang::En, Msg::Field, &["a", "b"]), "<gray>a: <white>b");
    }

    #[test]
    fn german_differs_from_english_for_prose() {
        assert_ne!(
            Msg::ReloadDone.template(Lang::En),
            Msg::ReloadDone.template(Lang::De)
        );
    }
}
