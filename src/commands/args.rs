//! Pure helpers of the commands: caps, argument splitting, tab completion and the preparation
//! of parse results. Nothing here touches the SDK, so everything is unit tested.

use crate::engine::format;

/// The most list lines one command prints; the rest is summarised as "... and N more".
pub const MAX_LINES: usize = 50;

/// The most tab-completion suggestions one argument offers.
pub const MAX_SUGGESTIONS: usize = 100;

/// The most characters of a parse result that are shown.
pub const MAX_RESULT_CHARS: usize = 2000;

/// The first `max` items and how many were left out.
pub fn cap_lines<T>(items: &[T], max: usize) -> (&[T], usize) {
    let shown = items.len().min(max);
    (&items[..shown], items.len() - shown)
}

/// The longest argument an error message repeats, in characters.
pub const MAX_ECHO_CHARS: usize = 48;

/// What the user typed, shortened for an error message (`...` marks the cut), so a huge
/// argument cannot flood the chat when it is echoed back.
pub fn echo(text: &str) -> String {
    if text.chars().count() <= MAX_ECHO_CHARS {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(MAX_ECHO_CHARS).collect();
    cut.push_str("...");
    cut
}

/// Keeps the items that start with `typed` (ignoring case), at most [`MAX_SUGGESTIONS`] of
/// them. Items with whitespace are dropped: they would split the argument they complete.
pub fn starting_with<I>(typed: &str, items: I) -> Vec<String>
where
    I: IntoIterator<Item = String>,
{
    let typed = typed.to_lowercase();
    items
        .into_iter()
        .filter(|i| !i.contains(char::is_whitespace) && i.to_lowercase().starts_with(&typed))
        .take(MAX_SUGGESTIONS)
        .collect()
}

/// Who a parse is done for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target<'a> {
    /// The sender (`me`).
    Me,
    /// Nobody (`--null`): placeholders that need a player stay as written.
    Null,
    /// An online player by name.
    Name(&'a str),
}

impl<'a> Target<'a> {
    /// Reads a word as a target.
    pub fn of(word: &'a str) -> Self {
        if word.eq_ignore_ascii_case("me") {
            Self::Me
        } else if word == "--null" {
            Self::Null
        } else {
            Self::Name(word)
        }
    }
}

/// Splits the first whitespace-separated word off a line. Both parts are trimmed.
pub fn split_first(line: &str) -> (&str, &str) {
    let line = line.trim();
    match line.split_once(char::is_whitespace) {
        Some((first, rest)) => (first, rest.trim()),
        None => (line, ""),
    }
}

/// The arguments of `parse`: a target and the text.
pub fn split_parse(line: &str) -> (&str, &str) {
    split_first(line)
}

/// The arguments of `parserel`: two targets and the text.
pub fn split_parserel(line: &str) -> (&str, &str, &str) {
    let (first, rest) = split_first(line);
    let (second, text) = split_first(rest);
    (first, second, text)
}

/// Completes the last word of a free-form line. `slots[i]` holds what fits at the i-th word;
/// after the last slot a word that starts with `open` (`%` or `{`) is completed with
/// `<open><identifier>_`. The results contain the whole line typed so far, because the
/// suggestion replaces the argument.
pub fn line_suggestions(
    remaining: &str,
    slots: &[Vec<String>],
    open: char,
    identifiers: &[String],
) -> Vec<String> {
    let (done, partial) = match remaining.rfind(char::is_whitespace) {
        Some(at) => remaining.split_at(at + 1),
        None => ("", remaining),
    };
    let index = done.split_whitespace().count();
    let items: Vec<String> = match slots.get(index) {
        Some(slot) => slot.clone(),
        None if partial.starts_with(open) => identifiers
            .iter()
            .map(|id| format!("{open}{id}_"))
            .collect(),
        None => Vec::new(),
    };
    starting_with(partial, items)
        .into_iter()
        .map(|item| format!("{done}{item}"))
        .collect()
}

/// A parse result ready to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The text: with `§` colour codes when colours are translated, raw otherwise. It is sent
    /// as plain or legacy text, never as MiniMessage.
    pub text: String,
    /// Whether the result was cut at [`MAX_RESULT_CHARS`].
    pub truncated: bool,
}

/// Cuts a result to `max` characters and translates `&` codes when `translate` is set.
pub fn prepare_result(result: &str, translate: bool, max: usize) -> Shown {
    let truncated = result.chars().count() > max;
    let cut: String = result.chars().take(max).collect();
    Shown {
        text: if translate {
            format::colorize(&cut)
        } else {
            cut
        },
        truncated,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn caps_report_what_is_left() {
        let items = [1, 2, 3, 4, 5];
        assert_eq!(cap_lines(&items, 3), (&items[..3], 2));
        assert_eq!(cap_lines(&items, 9), (&items[..], 0));
        assert_eq!(cap_lines::<i32>(&[], 3).1, 0);
    }

    #[test]
    fn suggestions_are_capped_and_filtered() {
        let many: Vec<String> = (0..500).map(|i| format!("a{i}")).collect();
        assert_eq!(starting_with("a", many).len(), MAX_SUGGESTIONS);
        assert_eq!(
            starting_with("PL", v(&["player", "world", "a b"])),
            ["player"]
        );
        assert!(starting_with("", v(&["a b"])).is_empty());
    }

    #[test]
    fn echoes_are_shortened_on_a_character_boundary() {
        assert_eq!(echo("Steve"), "Steve");
        let long = "\u{e9}".repeat(1000);
        let out = echo(&long);
        assert_eq!(out.chars().count(), MAX_ECHO_CHARS + 3);
        assert!(out.ends_with("\u{e9}..."));
    }

    #[test]
    fn targets_are_recognised() {
        assert_eq!(Target::of("me"), Target::Me);
        assert_eq!(Target::of("ME"), Target::Me);
        assert_eq!(Target::of("--null"), Target::Null);
        assert_eq!(Target::of("Steve"), Target::Name("Steve"));
        assert_eq!(Target::of("--NULL"), Target::Name("--NULL"));
    }

    #[test]
    fn lines_are_split() {
        assert_eq!(split_parse("me hello  world "), ("me", "hello  world"));
        assert_eq!(split_parse("  me   %a_b% x"), ("me", "%a_b% x"));
        assert_eq!(split_parse("me"), ("me", ""));
        assert_eq!(split_parse(""), ("", ""));
        assert_eq!(split_parserel("a b hi %rel_x%"), ("a", "b", "hi %rel_x%"));
        assert_eq!(split_parserel("a b"), ("a", "b", ""));
        assert_eq!(split_parserel("a"), ("a", "", ""));
    }

    #[test]
    fn percent_and_braces_pass_through_splitting() {
        assert_eq!(
            split_parse("me %player_name% {player_x} 100%"),
            ("me", "%player_name% {player_x} 100%")
        );
    }

    #[test]
    fn parse_lines_complete_target_then_identifiers() {
        let slots = [v(&["me", "--null", "Alex", "Steve"])];
        let ids = v(&["player", "server", "math"]);
        assert_eq!(
            line_suggestions("", &slots, '%', &ids),
            ["me", "--null", "Alex", "Steve"]
        );
        assert_eq!(line_suggestions("s", &slots, '%', &ids), ["Steve"]);
        assert!(line_suggestions("me hello", &slots, '%', &ids).is_empty());
        assert_eq!(
            line_suggestions("me hi %pl", &slots, '%', &ids),
            ["me hi %player_"]
        );
        assert_eq!(line_suggestions("me %", &slots, '%', &ids).len(), 3);
        assert_eq!(
            line_suggestions("me {s", &slots, '{', &ids),
            ["me {server_"]
        );
    }

    #[test]
    fn parserel_lines_complete_two_players() {
        let names = v(&["Alex", "Steve"]);
        let slots = [names.clone(), names];
        let ids = v(&["rel"]);
        assert_eq!(
            line_suggestions("Alex S", &slots, '%', &ids),
            ["Alex Steve"]
        );
        assert_eq!(
            line_suggestions("Alex Steve %r", &slots, '%', &ids),
            ["Alex Steve %rel_"]
        );
    }

    #[test]
    fn suggestions_stay_capped_for_identifiers() {
        let ids: Vec<String> = (0..300).map(|i| format!("id{i}")).collect();
        assert_eq!(
            line_suggestions("me %", &[v(&["me"])], '%', &ids).len(),
            MAX_SUGGESTIONS
        );
    }

    #[test]
    fn results_are_cut_and_coloured_on_demand() {
        let shown = prepare_result("&aHi", true, 100);
        assert_eq!(shown.text, "§aHi");
        assert!(!shown.truncated);
        let raw = prepare_result("&aHi", false, 100);
        assert_eq!(raw.text, "&aHi");
        let cut = prepare_result("abcdef", false, 3);
        assert_eq!((cut.text.as_str(), cut.truncated), ("abc", true));
        let wide = prepare_result("ääää", false, 2);
        assert_eq!(wide.text, "ää");
    }

    #[test]
    fn minimessage_in_a_result_is_left_alone() {
        let shown = prepare_result("<red>x</red> \\<b>", false, 100);
        assert_eq!(shown.text, "<red>x</red> \\<b>");
    }
}
