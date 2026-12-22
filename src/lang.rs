//! Messages in the player's language (owned by the commands agent).
//!
//! Stub: only the language choice exists. English is the default; German is used for clients
//! whose locale starts with `de` (or the configured language when the locale is unknown).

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_language_from_the_locale() {
        assert_eq!(Lang::from_locale("de_DE"), Lang::De);
        assert_eq!(Lang::from_locale("en_us"), Lang::En);
        assert_eq!(Lang::from_code("de"), Lang::De);
        assert_eq!(Lang::from_code(""), Lang::En);
    }
}
