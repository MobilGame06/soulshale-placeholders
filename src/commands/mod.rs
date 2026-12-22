//! The `/papi` command (alias `/placeholderapi`).
//!
//! # Permission nodes
//!
//! Every command needs `soulshale-placeholders.command` (the root) and the node of its own
//! subcommand. The console always passes. All nodes default to operators only. The host does
//! no wildcard expansion; a permissions plugin that does (such as `soulshale-perms`) grants
//! `soulshale-placeholders.*` as a whole. `soulshale-placeholders.admin` is registered as the
//! name for "everything" so that permission plugins and editors list it, but the host cannot
//! make it imply the other nodes by itself.
//!
//! * `soulshale-placeholders.command`: the root; `help` needs only this.
//! * `soulshale-placeholders.{list,info,parse,bcparse,parserel,reload,version,enable,disable,
//!   unregister,dump,debug}`: one node per subcommand.
//!
//! Every subcommand literal carries `requires(node)`, so a player without the node neither
//! gets it in tab completion nor any usage or feedback for it, and the help lists only the
//! lines the sender may use (the console sees all). No container literals exist, so no
//! synthetic visibility nodes are needed.
//!
//! # Notes
//!
//! * `parse` and `bcparse` resolve both syntaxes (`%id_params%` and `{id_params}`), like the
//!   host. `bcparse` broadcasts the result to all online players.
//! * The argument that holds the text is one greedy string, because a `Word` refuses `%` and
//!   `*`. The parser passes `%`, `{` and `}` through; the host does not rewrite them.
//! * Results are never read as MiniMessage: they are sent as plain text, or as legacy text
//!   when `format.translate_colors` is on.
//! * `enable`, `disable`, `unregister` and `debug` last until the next reload. `unregister`
//!   removes expansions from this plugin's registry only; namespaces of other plugins are not
//!   ours to remove.

mod args;
#[cfg(test)]
mod edge_tests;
mod help;
mod view;

use soulshale_plugin::prelude::*;
use soulshale_plugin::services::{self, Contract};
use soulshale_plugin::{Concurrent, Invocation, Load, Sender};

use self::args::{
    MAX_LINES, MAX_RESULT_CHARS, Target, cap_lines, echo, line_suggestions, prepare_result,
    split_parse, split_parserel, starting_with,
};
use self::help::{HELP, NODES, ROOT, help_page, help_pages, node, visible_help};
use self::view::{DumpData, OWN_PLUGIN};
use crate::engine::Registry;
use crate::engine::format;
use crate::lang::{self, Lang, Msg};
use crate::state::Placeholders;

/// The reply context of one command run.
struct Cx<'a, 'b> {
    inv: &'a Invocation<'b>,
    lang: Lang,
}

impl<'a, 'b> Cx<'a, 'b> {
    fn new(ph: &'a Placeholders, inv: &'a Invocation<'b>) -> Self {
        let configured = Lang::from_code(&ph.registry.settings().general.language);
        let lang = match inv.sender() {
            Sender::Player(uuid) => ph
                .snapshot
                .player(uuid)
                .and_then(|p| p.locale)
                .map_or(configured, |l| Lang::from_locale(&l)),
            _ => configured,
        };
        Self { inv, lang }
    }

    fn say(&self, msg: Msg, args: &[&str]) -> Result<()> {
        self.inv.reply(&lang::text(self.lang, msg, args))
    }

    fn say_markup(&self, markup: &str) -> Result<()> {
        self.inv.reply(&Text::mini(markup))
    }

    fn lines(&self, lines: &[String]) -> Result<()> {
        for line in lines {
            self.say_markup(line)?;
        }
        Ok(())
    }

    fn done(&self, msg: Msg, args: &[&str]) -> Result<i32> {
        self.say(msg, args)?;
        Ok(1)
    }

    fn fail(&self, msg: Msg, args: &[&str]) -> Result<i32> {
        self.say(msg, args)?;
        Ok(0)
    }
}

/// Whether the sender may use a node. The console (and anything that is not a player) may do
/// everything; a player is asked on the server, which is what decides when it runs a command.
fn sender_has(inv: &Invocation<'_>, node: &str) -> bool {
    match inv.sender() {
        Sender::Player(uuid) => Player::new(uuid).has_permission(node).unwrap_or(false),
        _ => true,
    }
}

fn online_names() -> Vec<String> {
    Player::online()
        .unwrap_or_default()
        .iter()
        .filter_map(|p| p.name().ok())
        .collect()
}

fn identifiers(registry: &Registry) -> Vec<String> {
    registry.list().into_iter().map(|e| e.identifier).collect()
}

/// Providers of other plugins as `(plugin, namespace)`; empty when the host cannot say.
fn host_providers() -> Vec<(String, String)> {
    services::providers(Contract::Placeholders)
        .unwrap_or_default()
        .into_iter()
        .map(|p| (p.plugin, p.name))
        .collect()
}

/// Switches `general.debug` without touching what `enable` and `disable` did this session
/// (replacing the settings re-applies the config's `disabled` list).
fn set_debug(registry: &Registry, on: bool) {
    let states: Vec<(String, bool)> = registry
        .list()
        .into_iter()
        .map(|e| (e.identifier, e.enabled))
        .collect();
    let mut settings = (*registry.settings()).clone();
    settings.general.debug = on;
    registry.set_settings(settings);
    for (id, enabled) in states {
        registry.set_enabled(&id, enabled);
    }
}

fn on_off(cx: &Cx<'_, '_>, on: bool) -> String {
    lang::word(cx.lang, if on { Msg::OnWord } else { Msg::OffWord }, &[])
}

// Handlers.

fn help(ph: &Placeholders, inv: &Invocation<'_>) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let shown = visible_help(HELP, &|n| sender_has(inv, n));
    if shown.is_empty() {
        return cx.fail(Msg::HelpNone, &[]);
    }
    let (page, lines) = help_page(&shown, inv.int("page").unwrap_or(1));
    let pages = help_pages(shown.len());
    cx.say_markup(&lang::render(
        cx.lang,
        Msg::HelpHeader,
        &[&page.to_string(), &pages.to_string()],
    ))?;
    for line in lines {
        let about = match cx.lang {
            Lang::En => line.en,
            Lang::De => line.de,
        };
        cx.say_markup(&lang::render(cx.lang, Msg::HelpLine, &[line.usage, about]))?;
    }
    Ok(1)
}

fn version(ph: &Placeholders, inv: &Invocation<'_>) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let enabled = ph.registry.list().iter().filter(|e| e.enabled).count();
    cx.done(
        Msg::VersionLine,
        &[env!("CARGO_PKG_VERSION"), &enabled.to_string()],
    )
}

fn list(ph: &Placeholders, inv: &Invocation<'_>) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let rows = view::list_rows(&ph.registry.list(), &host_providers());
    if rows.is_empty() {
        return cx.fail(Msg::ListEmpty, &[]);
    }
    cx.lines(&view::list_lines(cx.lang, &rows))?;
    Ok(1)
}

fn info(ph: &Placeholders, inv: &Invocation<'_>) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let typed = inv.string("expansion").unwrap_or_default();
    if let Some(info) = ph.registry.info(typed) {
        cx.lines(&view::info_lines(cx.lang, &info))?;
        return Ok(1);
    }
    // A namespace another plugin registered with the host.
    let wanted = typed.to_ascii_lowercase();
    let other = host_providers()
        .into_iter()
        .find(|(plugin, name)| plugin != OWN_PLUGIN && name.eq_ignore_ascii_case(&wanted));
    match other {
        Some((plugin, name)) => {
            cx.say_markup(&lang::render(cx.lang, Msg::InfoHeader, &[&name]))?;
            cx.say_markup(&lang::render(
                cx.lang,
                Msg::Field,
                &[&lang::word(cx.lang, Msg::LabelOwner, &[]), &plugin],
            ))?;
            Ok(1)
        }
        None => cx.fail(Msg::UnknownExpansion, &[&echo(typed)]),
    }
}

/// Which parse command runs.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Show,
    Broadcast,
}

/// A target resolved to the player to parse for, or the message that explains why not.
fn resolve_target(
    sender: &Sender,
    target: Target<'_>,
) -> std::result::Result<Option<Uuid>, (Msg, String)> {
    match target {
        Target::Null => Ok(None),
        Target::Me => match sender {
            Sender::Player(uuid) => Ok(Some(*uuid)),
            _ => Err((Msg::MeNeedsPlayer, String::new())),
        },
        Target::Name(name) => Player::find(name)
            .map(|p| Some(p.uuid()))
            .map_err(|_| (Msg::PlayerNotOnline, echo(name))),
    }
}

fn shown_text(ph: &Placeholders, result: &str) -> (Text, bool, String) {
    let translate = ph.registry.settings().format.translate_colors;
    let shown = prepare_result(result, translate, MAX_RESULT_CHARS);
    let text = if translate {
        Text::legacy_section(&shown.text)
    } else {
        Text::plain(shown.text.clone())
    };
    (text, shown.truncated, shown.text)
}

fn parse(ph: &Placeholders, inv: &Invocation<'_>, mode: Mode) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let line = inv.string("line").unwrap_or_default();
    let (target_word, text) = split_parse(line);
    if target_word.is_empty() {
        return cx.fail(Msg::MissingTarget, &[]);
    }
    let sender = inv.sender();
    let player = match resolve_target(&sender, Target::of(target_word)) {
        Ok(player) => player,
        Err((msg, arg)) => return cx.fail(msg, &[&arg]),
    };
    if text.is_empty() {
        return cx.fail(Msg::MissingText, &[]);
    }
    let result = ph.registry.resolve_all(player, None, text);
    let (out, truncated, shown) = shown_text(ph, &result);
    match mode {
        Mode::Show => {
            let who = match Target::of(target_word) {
                Target::Null => lang::word(cx.lang, Msg::NullWord, &[]),
                _ => echo(target_word),
            };
            cx.say(Msg::ParseHeader, &[&who])?;
            inv.reply(&out)?;
        }
        Mode::Broadcast => {
            let mut sent = 0;
            for p in Player::online().unwrap_or_default() {
                let (text, _, _) = shown_text(ph, &result);
                if p.send(text).is_ok() {
                    sent += 1;
                }
            }
            soulshale_plugin::info!("{}", format::strip_colors(&shown));
            cx.say(Msg::Broadcast, &[&sent.to_string()])?;
        }
    }
    if truncated {
        cx.say(Msg::ParseTruncated, &[&MAX_RESULT_CHARS.to_string()])?;
    }
    Ok(1)
}

fn parserel(ph: &Placeholders, inv: &Invocation<'_>) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let line = inv.string("line").unwrap_or_default();
    let (first, second, text) = split_parserel(line);
    if first.is_empty() || second.is_empty() {
        return cx.fail(Msg::MissingTarget, &[]);
    }
    let sender = inv.sender();
    let mut players = [Uuid::from_u128(0); 2];
    for (slot, word) in players.iter_mut().zip([first, second]) {
        // `--null` makes no sense here: it is looked up as a name and not found.
        let target = match Target::of(word) {
            Target::Null => Target::Name(word),
            other => other,
        };
        match resolve_target(&sender, target) {
            Ok(Some(uuid)) => *slot = uuid,
            Ok(None) => return cx.fail(Msg::MissingTarget, &[]),
            Err((msg, arg)) => return cx.fail(msg, &[&arg]),
        }
    }
    if text.is_empty() {
        return cx.fail(Msg::MissingText, &[]);
    }
    let result = ph
        .registry
        .resolve_all(Some(players[0]), Some(players[1]), text);
    let (out, truncated, _) = shown_text(ph, &result);
    cx.say(Msg::ParseRelHeader, &[&echo(first), &echo(second)])?;
    inv.reply(&out)?;
    if truncated {
        cx.say(Msg::ParseTruncated, &[&MAX_RESULT_CHARS.to_string()])?;
    }
    Ok(1)
}

fn reload(ph: &Placeholders, inv: &Invocation<'_>) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let report = ph.reload();
    cx.say(Msg::ReloadDone, &[&report.expansions.to_string()])?;
    if !report.warnings.is_empty() {
        cx.say(
            Msg::ReloadWarningHead,
            &[&report.warnings.len().to_string()],
        )?;
        let (shown, hidden) = cap_lines(&report.warnings, MAX_LINES);
        for warning in shown {
            cx.say_markup(&lang::render(cx.lang, Msg::ReloadWarning, &[warning]))?;
        }
        if hidden > 0 {
            cx.say_markup(&lang::render(cx.lang, Msg::More, &[&hidden.to_string()]))?;
        }
    }
    Ok(1)
}

fn switch(ph: &Placeholders, inv: &Invocation<'_>, enable: bool) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let id = inv.string("expansion").unwrap_or_default();
    if !ph.registry.set_enabled(id, enable) {
        return cx.fail(Msg::UnknownExpansion, &[&echo(id)]);
    }
    let id = id.to_ascii_lowercase();
    ph.debug(&format!(
        "{id} switched {}",
        if enable { "on" } else { "off" }
    ));
    cx.done(if enable { Msg::Enabled } else { Msg::Disabled }, &[&id])
}

fn unregister(ph: &Placeholders, inv: &Invocation<'_>) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let id = inv.string("expansion").unwrap_or_default();
    if !ph.registry.unregister(id) {
        return cx.fail(Msg::UnknownExpansion, &[&echo(id)]);
    }
    cx.done(Msg::Unregistered, &[&id.to_ascii_lowercase()])
}

fn dump(ph: &Placeholders, inv: &Invocation<'_>) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let settings = ph.registry.settings();
    let all = ph.registry.list();
    let data = DumpData {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        expansions: all.len(),
        enabled: all.iter().filter(|e| e.enabled).count(),
        others: host_providers()
            .into_iter()
            .filter(|(plugin, name)| plugin != OWN_PLUGIN && !name.is_empty())
            .collect(),
        debug: settings.general.debug,
        language: settings.general.language.clone(),
        translate_colors: settings.format.translate_colors,
        max_depth: settings.general.max_depth,
        refresh_ticks: settings.snapshot.refresh_ticks,
        disabled: settings.disabled.clone(),
    };
    cx.lines(&view::dump_lines(cx.lang, &data))?;
    Ok(1)
}

fn debug(ph: &Placeholders, inv: &Invocation<'_>, wanted: Option<bool>) -> Result<i32> {
    let cx = Cx::new(ph, inv);
    let now = ph.registry.settings().general.debug;
    let next = wanted.unwrap_or(!now);
    set_debug(&ph.registry, next);
    cx.done(Msg::DebugState, &[&on_off(&cx, next)])
}

// The tree.

type Cmd = Command<Placeholders, Concurrent>;

fn expansion_argument() -> Cmd {
    Cmd::argument("expansion", ArgType::Word)
        .suggests(|ph, _, req| Ok(starting_with(req.remaining(), identifiers(&ph.registry))))
}

fn text_argument(open: char, players: usize) -> Cmd {
    Cmd::argument("line", ArgType::GreedyString).suggests(move |ph, _, req| {
        let mut names = online_names();
        let slots = if players == 1 {
            names.extend(["me".to_owned(), "--null".to_owned()]);
            vec![names]
        } else {
            names.push("me".to_owned());
            vec![names.clone(), names]
        };
        Ok(line_suggestions(
            req.remaining(),
            &slots,
            open,
            &identifiers(&ph.registry),
        ))
    })
}

/// The whole tree under a root literal.
fn root(name: &str) -> Cmd {
    let help_tree = Cmd::literal("help")
        .then(
            Cmd::argument(
                "page",
                ArgType::Integer {
                    min: Some(1),
                    max: None,
                },
            )
            .executes(|ph, _, inv| help(ph, inv)),
        )
        .executes(|ph, _, inv| help(ph, inv));
    Cmd::literal(name)
        .requires(ROOT)
        .executes(|ph, _, inv| help(ph, inv))
        .then(help_tree)
        .then(
            Cmd::literal("version")
                .requires(&node("version"))
                .executes(|ph, _, inv| version(ph, inv)),
        )
        .then(
            Cmd::literal("list")
                .requires(&node("list"))
                .executes(|ph, _, inv| list(ph, inv)),
        )
        .then(
            Cmd::literal("info")
                .requires(&node("info"))
                .then(expansion_argument().executes(|ph, _, inv| info(ph, inv))),
        )
        .then(
            Cmd::literal("parse")
                .requires(&node("parse"))
                .then(text_argument('%', 1).executes(|ph, _, inv| parse(ph, inv, Mode::Show))),
        )
        .then(
            Cmd::literal("bcparse")
                .requires(&node("bcparse"))
                .then(text_argument('{', 1).executes(|ph, _, inv| parse(ph, inv, Mode::Broadcast))),
        )
        .then(
            Cmd::literal("parserel")
                .requires(&node("parserel"))
                .then(text_argument('%', 2).executes(|ph, _, inv| parserel(ph, inv))),
        )
        .then(
            Cmd::literal("reload")
                .requires(&node("reload"))
                .executes(|ph, _, inv| reload(ph, inv)),
        )
        .then(
            Cmd::literal("enable")
                .requires(&node("enable"))
                .then(expansion_argument().executes(|ph, _, inv| switch(ph, inv, true))),
        )
        .then(
            Cmd::literal("disable")
                .requires(&node("disable"))
                .then(expansion_argument().executes(|ph, _, inv| switch(ph, inv, false))),
        )
        .then(
            Cmd::literal("unregister")
                .requires(&node("unregister"))
                .then(expansion_argument().executes(|ph, _, inv| unregister(ph, inv))),
        )
        .then(
            Cmd::literal("dump")
                .requires(&node("dump"))
                .executes(|ph, _, inv| dump(ph, inv)),
        )
        .then(
            Cmd::literal("debug")
                .requires(&node("debug"))
                .executes(|ph, _, inv| debug(ph, inv, None))
                .then(Cmd::literal("on").executes(|ph, _, inv| debug(ph, inv, Some(true))))
                .then(Cmd::literal("off").executes(|ph, _, inv| debug(ph, inv, Some(false)))),
        )
}

/// Registers the permission nodes and the commands `/papi` and `/placeholderapi`.
pub fn register(load: &mut Load<Placeholders, Concurrent>) -> Result<()> {
    for n in NODES {
        load.permission(n, PermissionDefault::Op)?;
    }
    load.command(root("papi"))?;
    load.command(root("placeholderapi"))?;
    soulshale_plugin::info!("registered /papi with {} permission nodes", NODES.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;
    use crate::snapshot::Snapshot;

    #[test]
    fn the_tree_builds_for_both_roots() {
        let _ = root("papi");
        let _ = root("placeholderapi");
    }

    #[test]
    fn every_subcommand_node_is_registered() {
        for sub in [
            "list",
            "info",
            "parse",
            "bcparse",
            "parserel",
            "reload",
            "version",
            "enable",
            "disable",
            "unregister",
            "dump",
            "debug",
        ] {
            assert!(NODES.contains(&node(sub).as_str()), "{sub}");
        }
    }

    #[test]
    fn debug_keeps_session_switches() {
        let registry = Registry::new(Settings::default(), Snapshot::new());
        struct E;
        impl crate::engine::Expansion for E {
            fn identifier(&self) -> &str {
                "e"
            }
            fn author(&self) -> &str {
                "t"
            }
            fn version(&self) -> &str {
                "1"
            }
            fn placeholders(&self) -> Vec<String> {
                Vec::new()
            }
            fn request(&self, _: &crate::engine::Context<'_>, _: &str) -> Option<String> {
                None
            }
        }
        registry.register(std::sync::Arc::new(E), "test").unwrap();
        assert!(registry.set_enabled("e", false));
        set_debug(&registry, true);
        assert!(registry.settings().general.debug);
        assert!(!registry.info("e").unwrap().enabled);
        set_debug(&registry, false);
        assert!(!registry.settings().general.debug);
        assert!(!registry.info("e").unwrap().enabled);
    }

    #[test]
    fn targets_resolve_without_the_host() {
        let player = Sender::Player(Uuid::from_u128(7));
        assert!(
            resolve_target(&Sender::Console, Target::Null)
                .unwrap()
                .is_none()
        );
        let me = resolve_target(&player, Target::Me).unwrap().unwrap();
        assert_eq!(me.to_u128(), 7);
        let err = resolve_target(&Sender::Console, Target::Me).unwrap_err();
        assert_eq!(err.0, Msg::MeNeedsPlayer);
    }
}
