//! The help table: which line needs which permission node, filtered and paged.

/// The node every `/papi` command needs.
pub const ROOT: &str = "soulshale-placeholders.command";

/// Every permission node the plugin registers, with the default `op`.
pub const NODES: &[&str] = &[
    ROOT,
    "soulshale-placeholders.admin",
    "soulshale-placeholders.list",
    "soulshale-placeholders.info",
    "soulshale-placeholders.parse",
    "soulshale-placeholders.bcparse",
    "soulshale-placeholders.parserel",
    "soulshale-placeholders.reload",
    "soulshale-placeholders.version",
    "soulshale-placeholders.enable",
    "soulshale-placeholders.disable",
    "soulshale-placeholders.unregister",
    "soulshale-placeholders.dump",
    "soulshale-placeholders.debug",
];

/// The node of a subcommand.
pub fn node(sub: &str) -> String {
    format!("soulshale-placeholders.{sub}")
}

/// One help line: usage, English text, German text and the node that makes it usable.
pub struct HelpEntry {
    pub usage: &'static str,
    pub en: &'static str,
    pub de: &'static str,
    pub node: &'static str,
}

const fn entry(
    usage: &'static str,
    en: &'static str,
    de: &'static str,
    node: &'static str,
) -> HelpEntry {
    HelpEntry {
        usage,
        en,
        de,
        node,
    }
}

/// The help lines, in the order they are printed.
pub const HELP: &[HelpEntry] = &[
    entry(
        "/papi help [page]",
        "Shows this help",
        "Zeigt diese Hilfe",
        ROOT,
    ),
    entry(
        "/papi version",
        "Shows the version",
        "Zeigt die Version",
        "soulshale-placeholders.version",
    ),
    entry(
        "/papi list",
        "Lists the placeholder namespaces",
        "Listet die Platzhalter-Namensräume",
        "soulshale-placeholders.list",
    ),
    entry(
        "/papi info <expansion>",
        "Shows an expansion and its placeholders",
        "Zeigt eine Erweiterung und ihre Platzhalter",
        "soulshale-placeholders.info",
    ),
    entry(
        "/papi parse <player|me|--null> <text>",
        "Resolves placeholders and shows the result",
        "Löst Platzhalter auf und zeigt das Ergebnis",
        "soulshale-placeholders.parse",
    ),
    entry(
        "/papi bcparse <player|me|--null> <text>",
        "Resolves placeholders and broadcasts the result",
        "Löst Platzhalter auf und sendet das Ergebnis an alle",
        "soulshale-placeholders.bcparse",
    ),
    entry(
        "/papi parserel <player> <player> <text>",
        "Resolves relational placeholders for two players",
        "Löst relationale Platzhalter für zwei Spieler auf",
        "soulshale-placeholders.parserel",
    ),
    entry(
        "/papi reload",
        "Reloads the config and rebuilds config-defined expansions",
        "Lädt die Config neu und baut konfigurierte Erweiterungen neu auf",
        "soulshale-placeholders.reload",
    ),
    entry(
        "/papi enable <expansion>",
        "Switches an expansion on until the next reload",
        "Schaltet eine Erweiterung bis zum nächsten Reload ein",
        "soulshale-placeholders.enable",
    ),
    entry(
        "/papi disable <expansion>",
        "Switches an expansion off until the next reload",
        "Schaltet eine Erweiterung bis zum nächsten Reload aus",
        "soulshale-placeholders.disable",
    ),
    entry(
        "/papi unregister <expansion>",
        "Removes an expansion until the next reload",
        "Entfernt eine Erweiterung bis zum nächsten Reload",
        "soulshale-placeholders.unregister",
    ),
    entry(
        "/papi dump",
        "Shows a debug summary (nothing is uploaded)",
        "Zeigt eine Debug-Zusammenfassung (es wird nichts hochgeladen)",
        "soulshale-placeholders.dump",
    ),
    entry(
        "/papi debug [on|off]",
        "Switches debug logging until the next reload",
        "Schaltet das Debug-Log bis zum nächsten Reload um",
        "soulshale-placeholders.debug",
    ),
];

/// Lines per help page.
pub const HELP_PAGE: usize = 8;

/// The help lines a sender may use: those whose node `has` accepts, in table order.
pub fn visible_help<'a>(lines: &'a [HelpEntry], has: &dyn Fn(&str) -> bool) -> Vec<&'a HelpEntry> {
    lines.iter().filter(|line| has(line.node)).collect()
}

/// The number of help pages for `count` lines (at least one).
pub fn help_pages(count: usize) -> usize {
    count.div_ceil(HELP_PAGE).max(1)
}

/// The lines of the page `typed` (clamped into range) and the clamped page number.
pub fn help_page<'a, 'b>(lines: &'b [&'a HelpEntry], typed: i64) -> (usize, &'b [&'a HelpEntry]) {
    let page = usize::try_from(typed)
        .unwrap_or(1)
        .clamp(1, help_pages(lines.len()));
    let start = ((page - 1) * HELP_PAGE).min(lines.len());
    let end = (start + HELP_PAGE).min(lines.len());
    (page, &lines[start..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_help_node_is_registered() {
        for line in HELP {
            assert!(NODES.contains(&line.node), "{}", line.node);
            assert!(!line.usage.is_empty() && !line.en.is_empty() && !line.de.is_empty());
        }
    }

    #[test]
    fn every_registered_node_but_admin_has_a_help_line() {
        for n in NODES {
            if n.ends_with(".admin") {
                continue;
            }
            assert!(HELP.iter().any(|l| l.node == *n), "{n}");
        }
    }

    #[test]
    fn nodes_are_unique_and_namespaced() {
        let mut seen = std::collections::BTreeSet::new();
        for n in NODES {
            assert!(n.starts_with("soulshale-placeholders."));
            assert!(seen.insert(*n), "{n}");
        }
        assert_eq!(node("list"), "soulshale-placeholders.list");
    }

    #[test]
    fn help_filters_by_node() {
        assert_eq!(visible_help(HELP, &|_| true).len(), HELP.len());
        assert!(visible_help(HELP, &|_| false).is_empty());
        let shown = visible_help(HELP, &|n| n == "soulshale-placeholders.dump");
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].usage, "/papi dump");
        let only_root = visible_help(HELP, &|n| n == ROOT);
        assert_eq!(only_root.len(), 1);
        assert!(only_root[0].usage.starts_with("/papi help"));
    }

    #[test]
    fn pages_are_computed_from_the_filtered_list() {
        assert_eq!(help_pages(0), 1);
        assert_eq!(help_pages(HELP_PAGE), 1);
        assert_eq!(help_pages(HELP_PAGE + 1), 2);
        let all = visible_help(HELP, &|_| true);
        let (page, lines) = help_page(&all, 1);
        assert_eq!((page, lines.len()), (1, HELP_PAGE));
        let (page, lines) = help_page(&all, 9999);
        assert_eq!(page, help_pages(all.len()));
        assert!(!lines.is_empty());
        assert_eq!(help_page(&all, -4).0, 1);
        assert_eq!(help_page(&[], 3).1.len(), 0);
        let mut seen = 0;
        for p in 1..=i64::try_from(help_pages(all.len())).unwrap_or(1) {
            seen += help_page(&all, p).1.len();
        }
        assert_eq!(seen, HELP.len());
    }
}
