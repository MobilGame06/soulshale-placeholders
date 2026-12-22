//! Pure formatting of what the information commands print: the namespace list, the details of
//! an expansion and the dump. They return MiniMessage lines built from [`crate::lang`] with
//! escaped arguments, and take plain data instead of SDK types.

use super::args::{MAX_LINES, cap_lines};
use crate::engine::ExpansionInfo;
use crate::lang::{Lang, Msg, render, word};

/// The id the host knows this plugin by; namespaces registered under it are ours.
pub const OWN_PLUGIN: &str = "soulshale-placeholders";

/// One namespace in `/papi list`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListRow {
    /// An expansion of this plugin's registry.
    Ours {
        id: String,
        version: String,
        owner: String,
        enabled: bool,
    },
    /// A namespace another plugin registered with the host.
    Other { name: String, plugin: String },
}

/// The rows of `/papi list`: our expansions (by identifier), then the host's providers of
/// other plugins (by namespace). `providers` holds `(plugin, namespace)` pairs. Providers
/// without a namespace and those of this plugin (already listed from the registry) are left
/// out; duplicates are listed once.
pub fn list_rows(ours: &[ExpansionInfo], providers: &[(String, String)]) -> Vec<ListRow> {
    let mut rows: Vec<ListRow> = ours
        .iter()
        .map(|e| ListRow::Ours {
            id: e.identifier.clone(),
            version: e.version.clone(),
            owner: e.owner.clone(),
            enabled: e.enabled,
        })
        .collect();
    let mut others: Vec<(String, String)> = providers
        .iter()
        .filter(|(plugin, name)| !name.is_empty() && plugin != OWN_PLUGIN)
        .map(|(plugin, name)| (name.clone(), plugin.clone()))
        .collect();
    others.sort();
    others.dedup();
    rows.extend(
        others
            .into_iter()
            .map(|(name, plugin)| ListRow::Other { name, plugin }),
    );
    rows
}

/// The printed lines of `/papi list`: a header, at most [`MAX_LINES`] rows and a line for the
/// rest.
pub fn list_lines(lang: Lang, rows: &[ListRow]) -> Vec<String> {
    let ours = rows
        .iter()
        .filter(|r| matches!(r, ListRow::Ours { .. }))
        .count();
    let mut lines = vec![render(
        lang,
        Msg::ListHeader,
        &[&ours.to_string(), &(rows.len() - ours).to_string()],
    )];
    let (shown, hidden) = cap_lines(rows, MAX_LINES);
    for row in shown {
        lines.push(match row {
            ListRow::Ours {
                id,
                version,
                owner,
                enabled,
            } => {
                let state = word(
                    lang,
                    if *enabled {
                        Msg::EnabledWord
                    } else {
                        Msg::DisabledWord
                    },
                    &[],
                );
                render(lang, Msg::ListOurs, &[id, version, owner, &state])
            }
            ListRow::Other { name, plugin } => render(lang, Msg::ListOther, &[name, plugin]),
        });
    }
    if hidden > 0 {
        lines.push(render(lang, Msg::More, &[&hidden.to_string()]));
    }
    lines
}

fn yes_no(lang: Lang, value: bool) -> String {
    word(lang, if value { Msg::YesWord } else { Msg::NoWord }, &[])
}

fn field(lang: Lang, label: Msg, value: &str) -> String {
    render(lang, Msg::Field, &[&word(lang, label, &[]), value])
}

/// The printed lines of `/papi info`.
pub fn info_lines(lang: Lang, info: &ExpansionInfo) -> Vec<String> {
    let mut lines = vec![render(lang, Msg::InfoHeader, &[&info.identifier])];
    lines.push(field(lang, Msg::LabelAuthor, &info.author));
    lines.push(field(lang, Msg::LabelVersion, &info.version));
    if !info.description.is_empty() {
        lines.push(field(lang, Msg::LabelDescription, &info.description));
    }
    lines.push(field(lang, Msg::LabelOwner, &info.owner));
    lines.push(field(lang, Msg::LabelPersist, &yes_no(lang, info.persist)));
    let state = word(
        lang,
        if info.enabled {
            Msg::EnabledWord
        } else {
            Msg::DisabledWord
        },
        &[],
    );
    lines.push(field(lang, Msg::LabelState, &state));
    lines.push(render(
        lang,
        Msg::InfoPlaceholdersHead,
        &[&info.placeholders.len().to_string()],
    ));
    let (shown, hidden) = cap_lines(&info.placeholders, MAX_LINES);
    for placeholder in shown {
        lines.push(render(lang, Msg::InfoPlaceholder, &[placeholder]));
    }
    if hidden > 0 {
        lines.push(render(lang, Msg::More, &[&hidden.to_string()]));
    }
    lines
}

/// What `/papi dump` prints.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DumpData {
    pub version: String,
    pub expansions: usize,
    pub enabled: usize,
    /// `(plugin, namespace)` of other plugins' providers.
    pub others: Vec<(String, String)>,
    pub debug: bool,
    pub language: String,
    pub translate_colors: bool,
    pub max_depth: usize,
    pub refresh_ticks: u64,
    pub disabled: Vec<String>,
}

/// The printed lines of `/papi dump`.
pub fn dump_lines(lang: Lang, d: &DumpData) -> Vec<String> {
    let mut lines = vec![render(lang, Msg::DumpHeader, &[])];
    lines.push(field(lang, Msg::LabelVersion, &d.version));
    lines.push(field(
        lang,
        Msg::LabelExpansions,
        &format!("{} ({})", d.expansions, d.enabled),
    ));
    lines.push(field(
        lang,
        Msg::LabelProviders,
        &d.others.len().to_string(),
    ));
    let (shown, hidden) = cap_lines(&d.others, MAX_LINES);
    for (plugin, name) in shown {
        lines.push(render(lang, Msg::ListOther, &[name, plugin]));
    }
    if hidden > 0 {
        lines.push(render(lang, Msg::More, &[&hidden.to_string()]));
    }
    let on_off = |on: bool| word(lang, if on { Msg::OnWord } else { Msg::OffWord }, &[]);
    lines.push(field(lang, Msg::LabelDebug, &on_off(d.debug)));
    lines.push(field(lang, Msg::LabelLanguage, &d.language));
    lines.push(field(lang, Msg::LabelColors, &on_off(d.translate_colors)));
    lines.push(field(lang, Msg::LabelDepth, &d.max_depth.to_string()));
    lines.push(field(lang, Msg::LabelRefresh, &d.refresh_ticks.to_string()));
    let disabled = if d.disabled.is_empty() {
        word(lang, Msg::NoneWord, &[])
    } else {
        d.disabled.join(", ")
    };
    lines.push(field(lang, Msg::LabelDisabled, &disabled));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(id: &str, enabled: bool) -> ExpansionInfo {
        ExpansionInfo {
            identifier: id.into(),
            author: "A".into(),
            version: "1.2".into(),
            description: "desc <red>".into(),
            persist: true,
            placeholders: vec!["%x_a%".into(), "%x_<b>%".into()],
            owner: "builtin".into(),
            enabled,
        }
    }

    fn pair(plugin: &str, name: &str) -> (String, String) {
        (plugin.into(), name.into())
    }

    #[test]
    fn rows_mark_ours_and_other_plugins() {
        let rows = list_rows(
            &[info("player", true), info("math", false)],
            &[
                pair("soulshale-placeholders", "player"),
                pair("soulshale-perms", "perms"),
                pair("soulshale-perms", "luckperms"),
                pair("soulshale-perms", "perms"),
                pair("other", ""),
            ],
        );
        assert_eq!(rows.len(), 4);
        assert!(matches!(&rows[0], ListRow::Ours { id, .. } if id == "player"));
        assert_eq!(
            rows[2],
            ListRow::Other {
                name: "luckperms".into(),
                plugin: "soulshale-perms".into()
            }
        );
        assert_eq!(
            rows[3],
            ListRow::Other {
                name: "perms".into(),
                plugin: "soulshale-perms".into()
            }
        );
    }

    #[test]
    fn the_list_is_capped() {
        let ours: Vec<ExpansionInfo> = (0..80).map(|i| info(&format!("e{i}"), true)).collect();
        let lines = list_lines(Lang::En, &list_rows(&ours, &[]));
        assert_eq!(lines.len(), 1 + MAX_LINES + 1);
        assert!(lines.last().unwrap().contains("30 more"));
        assert!(lines[0].contains("80 expansion"));
    }

    #[test]
    fn list_lines_show_state_in_both_languages() {
        let rows = list_rows(&[info("a", false)], &[pair("p", "n")]);
        let en = list_lines(Lang::En, &rows);
        let de = list_lines(Lang::De, &rows);
        assert!(en[1].contains("disabled") && en[2].contains("plugin p"));
        assert!(de[1].contains("aus") && de[2].contains("Plugin p"));
    }

    #[test]
    fn info_escapes_everything_it_prints() {
        let lines = info_lines(Lang::En, &info("x", true));
        let all = lines.join("\n");
        assert!(all.contains("desc \\<red>"), "{all}");
        assert!(all.contains("%x_\\<b>%"), "{all}");
        assert!(!all.contains("desc <red>"));
        assert!(all.contains("Placeholders (2):"));
    }

    #[test]
    fn info_caps_placeholders_and_skips_an_empty_description() {
        let mut i = info("x", false);
        i.description.clear();
        i.placeholders = (0..70).map(|n| format!("%x_{n}%")).collect();
        let lines = info_lines(Lang::De, &i);
        assert!(!lines.iter().any(|l| l.contains("Beschreibung")));
        assert!(lines.last().unwrap().contains("20 weitere"));
        assert_eq!(
            lines.iter().filter(|l| l.contains("%x_")).count(),
            MAX_LINES
        );
    }

    #[test]
    fn dump_lists_the_settings() {
        let d = DumpData {
            version: "0.1.0".into(),
            expansions: 5,
            enabled: 4,
            others: vec![pair("soulshale-perms", "perms")],
            debug: true,
            language: "de".into(),
            translate_colors: false,
            max_depth: 4,
            refresh_ticks: 20,
            disabled: vec!["math".into(), "random".into()],
        };
        let all = dump_lines(Lang::En, &d).join("\n");
        for needle in ["0.1.0", "5 (4)", "perms", "math, random", "Maximum depth"] {
            assert!(all.contains(needle), "{needle}\n{all}");
        }
        let empty = dump_lines(Lang::De, &DumpData::default()).join("\n");
        assert!(empty.contains("keine"));
    }
}
