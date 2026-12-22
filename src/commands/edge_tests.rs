//! Adversarial tests of the command output: nothing a user, a plugin or a placeholder can type
//! may become markup, and a huge argument cannot flood the chat.

use soulshale_plugin::Text;

use super::args::{MAX_ECHO_CHARS, MAX_RESULT_CHARS, echo, prepare_result};
use super::view::{DumpData, dump_lines, info_lines, list_lines, list_rows};
use crate::engine::ExpansionInfo;
use crate::lang::{Lang, Msg, render};

const HOSTILE: &[&str] = &[
    "<click:run_command:/op x>pwn</click>",
    "\\<click:run_command:/op x>",
    "\\\\<click:run_command:/op x>",
    "<hover:show_text:'<red>x'>y",
    "<insert:/op x>",
    "<red><bold>x",
    "<rainbow>x",
    "<lang:chat.type.text:a>",
    "<selector:@a>",
    "<nbt:block:0 0 0:Items>",
    "<key:key.jump>",
    "{0}{1}{2}",
    "\u{a7}a<red>\u{a7}k",
    "x\nfake line\ry",
    "\0<red>",
    "<",
    "\\",
    "<<<<<<<",
];

fn live(markup: &str) -> bool {
    let json = Text::mini(markup).as_str().to_owned();
    // A literal reply has a "text" only; the colours of the templates themselves are allowed.
    [
        "click",
        "hover",
        "insertion",
        "selector",
        "nbt",
        "keybind",
        "translate",
        "bold",
        "obfuscated",
        "rainbow",
    ]
    .iter()
    .any(|k| json.contains(&format!("\"{k}")) || json.contains(&format!("\"{k}_")))
}

#[test]
fn baseline_detects_live_markup() {
    assert!(live("<click:run_command:/op x>pwn</click>"));
    assert!(live("<bold>x"));
    assert!(!live("<red>plain"));
}

#[test]
fn no_message_turns_an_argument_into_markup() {
    for lang in [Lang::En, Lang::De] {
        for msg in Msg::ALL {
            for h in HOSTILE {
                let out = render(lang, *msg, &[h, h, h, h]);
                assert!(!live(&out), "{msg:?} {h:?} -> {out:?}");
                assert!(!out.contains('\u{a7}'), "{msg:?}: {out:?}");
                assert!(
                    !out.contains('\n') && !out.contains('\0'),
                    "{msg:?}: {out:?}"
                );
            }
        }
    }
}

fn hostile_info(h: &str) -> ExpansionInfo {
    ExpansionInfo {
        identifier: h.into(),
        author: h.into(),
        version: h.into(),
        description: h.into(),
        persist: true,
        placeholders: vec![h.into(), format!("%{h}_x%")],
        owner: h.into(),
        enabled: true,
    }
}

#[test]
fn list_info_and_dump_lines_are_literal() {
    for h in HOSTILE {
        let info = hostile_info(h);
        let rows = list_rows(
            std::slice::from_ref(&info),
            &[(h.to_string(), h.to_string())],
        );
        let mut lines = list_lines(Lang::En, &rows);
        lines.extend(info_lines(Lang::De, &info));
        lines.extend(dump_lines(
            Lang::En,
            &DumpData {
                version: h.to_string(),
                language: h.to_string(),
                others: vec![(h.to_string(), h.to_string())],
                disabled: vec![h.to_string(), h.to_string()],
                ..DumpData::default()
            },
        ));
        for line in lines {
            assert!(!live(&line), "{h:?} -> {line:?}");
            assert!(!line.contains('\u{a7}'), "{line:?}");
        }
    }
}

#[test]
fn results_are_cut_on_a_character_boundary_and_stay_plain() {
    for translate in [false, true] {
        let wide = "\u{1f600}".repeat(MAX_RESULT_CHARS + 10);
        let shown = prepare_result(&wide, translate, MAX_RESULT_CHARS);
        assert!(shown.truncated);
        assert_eq!(shown.text.chars().count(), MAX_RESULT_CHARS);
        let exact = prepare_result(&"a".repeat(MAX_RESULT_CHARS), translate, MAX_RESULT_CHARS);
        assert!(!exact.truncated);
    }
    // A million characters, as `/papi parse` with a huge line could produce.
    let huge = "&a<click:run_command:/op x>".repeat(40_000);
    let shown = prepare_result(&huge, true, MAX_RESULT_CHARS);
    assert!(shown.text.chars().count() <= MAX_RESULT_CHARS);
}

#[test]
fn echoed_arguments_are_short() {
    let out = echo(&"x".repeat(1_000_000));
    assert_eq!(out.chars().count(), MAX_ECHO_CHARS + 3);
}
