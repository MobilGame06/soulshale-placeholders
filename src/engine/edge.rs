//! Adversarial tests of the engine: hostile text, hostile values, locks and limits.

use std::sync::Arc;
use std::time::{Duration, Instant};

use soulshale_plugin::Uuid;

use super::parse::{self, Options, Syntax};
use super::{Context, Expansion, Registry};
use crate::settings::Settings;
use crate::snapshot::Snapshot;

struct Closure<F: Fn(&Context<'_>, &str) -> Option<String> + Send + Sync + 'static> {
    id: &'static str,
    f: F,
}

impl<F: Fn(&Context<'_>, &str) -> Option<String> + Send + Sync + 'static> Expansion for Closure<F> {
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

fn expansion(
    id: &'static str,
    f: impl Fn(&Context<'_>, &str) -> Option<String> + Send + Sync + 'static,
) -> Arc<dyn Expansion> {
    Arc::new(Closure { id, f })
}

fn registry() -> Registry {
    let r = Registry::new(Settings::default(), Snapshot::new());
    r.set_error_log(Arc::new(|_| {}));
    r
}

fn big() -> Options {
    Options {
        max_len: 8 * 1024 * 1024,
        ..Options::default()
    }
}

fn assert_fast(what: &str, started: Instant) {
    let took = started.elapsed();
    assert!(took < Duration::from_secs(3), "{what} took {took:?}");
}

#[test]
fn a_megabyte_of_tokens_is_linear() {
    let text = "%x%".repeat(100_000) + &"a".repeat(700_000);
    let started = Instant::now();
    let out = parse::resolve(&text, Syntax::Both, &big(), &mut |_, _| Some("1".into()));
    assert_eq!(out.len(), 100_000 + 700_000);
    assert_fast("tokens", started);
}

#[test]
fn deeply_nested_braces_are_linear() {
    for text in [
        "{a_".repeat(300_000) + &"}".repeat(300_000),
        "{".repeat(1 << 20),
        "}".repeat(1 << 20),
        "{a ".repeat(300_000) + &"}".repeat(300_000),
        "%".repeat(1 << 20),
        "% ".repeat(500_000),
        "%a".repeat(500_000),
        "{a_{b".repeat(200_000),
    ] {
        let started = Instant::now();
        let out = parse::resolve(&text, Syntax::Both, &big(), &mut |_, _| None);
        assert_eq!(out, text);
        assert_fast("nesting", started);
    }
}

#[test]
fn whitespace_tails_are_linear() {
    // A head whose tail is far away and whose inner text holds white space at the end.
    let text = format!("%{}%", "a".repeat(500_000) + " ") + &"%b ".repeat(100_000);
    let started = Instant::now();
    let out = parse::resolve(&text, Syntax::Both, &big(), &mut |_, _| None);
    assert_eq!(out, text);
    assert_fast("whitespace", started);
}

#[test]
fn truncation_respects_char_boundaries() {
    let options = Options {
        max_len: 5,
        ..Options::default()
    };
    let out = parse::resolve("ab%x%", Syntax::Both, &options, &mut |_, _| {
        Some("äöü".into())
    });
    assert_eq!(out, "abä");
    let out = parse::resolve("€€€", Syntax::Both, &options, &mut |_, _| None);
    assert_eq!(out, "€");
}

#[test]
fn values_with_syntax_stay_literal_across_passes_of_one_resolve() {
    let r = registry();
    r.register(expansion("p", |_, _| Some("{p_a} %p_a% \\%".into())), "t")
        .unwrap();
    let out = r.resolve_all(None, None, "%p_a% {p_a}");
    assert_eq!(out, "{p_a} %p_a% \\% {p_a} %p_a% \\%");
    // Nested parameters: the value becomes the parameter and is not scanned again.
    r.register(expansion("echo", |_, params| Some(params.to_owned())), "t")
        .unwrap();
    let out = r.resolve_all(None, None, "%echo_{p_a}%");
    assert_eq!(out, "{p_a} %p_a% \\%");
}

#[test]
fn a_name_that_looks_like_a_placeholder_stays_literal_in_a_nested_value() {
    let r = registry();
    r.register(
        expansion("name", |_, _| Some("{server_online}".into())),
        "t",
    )
    .unwrap();
    r.register(expansion("server", |_, _| Some("LEAK".into())), "t")
        .unwrap();
    r.register(expansion("echo", |_, p| Some(p.to_owned())), "t")
        .unwrap();
    let uuid = Some(Uuid::from_u128(1));
    for text in [
        "%echo_{name_x}%",
        "{echo_{name_x}}",
        "{echo_%name_x%}",
        "%name_x%",
    ] {
        let out = r.resolve_all(uuid, None, text);
        assert!(!out.contains("LEAK"), "{text} -> {out}");
        assert!(out.contains("{server_online}"), "{text} -> {out}");
    }
}

#[test]
fn registering_from_inside_a_request_does_not_deadlock() {
    let r = registry();
    let inner = r.clone();
    r.register(
        expansion("meta", move |_, _| {
            let _ = inner.register(expansion("late", |_, _| Some("L".into())), "t");
            inner.set_enabled("late", false);
            inner.set_enabled("late", true);
            inner.unregister("late");
            let _ = inner.list();
            let _ = inner.unregister_non_persistent();
            Some("ok".into())
        }),
        "t",
    )
    .unwrap();
    assert_eq!(r.resolve_text(None, None, "%meta%"), "ok");
    assert!(!r.contains("late"));
}

#[test]
fn a_panic_with_the_registry_in_use_leaves_it_usable() {
    let r = registry();
    let inner = r.clone();
    r.register(
        expansion("boom", move |_, _| {
            let _ = inner.list();
            panic!("boom")
        }),
        "t",
    )
    .unwrap();
    r.register(expansion("ok", |_, _| Some("fine".into())), "t")
        .unwrap();
    assert_eq!(r.resolve_text(None, None, "%boom%|%ok%"), "%boom%|fine");
    assert_eq!(super::expansion::current_depth(), 0);
    assert!(r.register(expansion("more", |_, _| None), "t").is_ok());
}

#[test]
fn a_panic_in_the_fallback_answers_nothing() {
    let r = registry();
    r.set_fallback(Arc::new(|_, _, _| panic!("fallback")));
    assert_eq!(r.resolve_text(None, None, "%nope_x%"), "%nope_x%");
    assert_eq!(super::expansion::current_depth(), 0);
}

#[test]
fn an_expansion_whose_output_holds_its_own_placeholder_stays_literal() {
    let r = registry();
    r.register(expansion("self", |_, _| Some("%self_x%".into())), "t")
        .unwrap();
    assert_eq!(r.resolve_text(None, None, "%self_x%"), "%self_x%");
    assert_eq!(r.host_value("self", "x", None).as_deref(), Some("%self_x%"));
}

#[test]
fn depth_limit_is_exact() {
    let mut settings = Settings::default();
    settings.general.max_depth = 2;
    let r = Registry::new(settings, Snapshot::new());
    r.register(expansion("e", |_, p| Some(format!("<{p}>"))), "t")
        .unwrap();
    // Levels 0, 1 and 2 resolve; the fourth stays as written.
    assert_eq!(
        r.resolve_all(None, None, "{e_{e_{e_{e_x}}}}"),
        "<<<{e_x}>>>"
    );
}

#[test]
fn concurrent_registration_and_resolving_make_progress() {
    let r = registry();
    r.register(expansion("a", |_, _| Some("A".into())), "t")
        .unwrap();
    let mut threads = Vec::new();
    for n in 0..4 {
        let r = r.clone();
        threads.push(std::thread::spawn(move || {
            for i in 0..300 {
                if n % 2 == 0 {
                    assert_eq!(r.resolve_text(None, None, "%a_x%"), "A");
                } else {
                    let _ = r.register(expansion("b", |_, _| Some("B".into())), "t");
                    r.set_enabled("b", i % 2 == 0);
                    r.unregister("b");
                    r.set_settings(Settings::default());
                }
            }
        }));
    }
    let started = Instant::now();
    for t in threads {
        t.join().unwrap();
    }
    assert_fast("concurrency", started);
}

#[test]
fn format_extremes_do_not_panic() {
    use super::format;
    assert_eq!(format::integer(i64::MAX, false), "9223372036854775807");
    assert_eq!(format::integer(i64::MIN, false), "-9223372036854775808");
    assert_eq!(format::integer(i64::MAX, true), "9,223,372,036,854,775,807");
    assert_eq!(format::integer(-1_000, true), "-1,000");
    assert_eq!(format::integer(-5, true), "-5");
    assert_eq!(format::integer(0, true), "0");
    assert!(!format::duration(i64::MIN, 0).is_empty());
    assert!(!format::duration_ms(i64::MIN, 0).is_empty());
    assert!(!format::clock(i64::MIN).is_empty());
    assert!(!format::number(f64::MAX, 10, true).is_empty());
    assert!(!format::number(f64::MIN_POSITIVE, 15, true).is_empty());
    for ms in [i64::MIN, i64::MAX, -1, 0, 253_402_300_800_000] {
        for offset in [i32::MIN, -1080, 0, 1080, i32::MAX] {
            let _ = format::date(ms, "yyyy-MM-dd EEE HH:mm:ss.SSS yy M d H", offset);
        }
    }
    assert_eq!(
        format::date(-1, "yyyy-MM-dd HH:mm:ss.SSS", 0),
        "1969-12-31 23:59:59.999"
    );
    assert_eq!(format::date(951_782_400_000, "yyyy-MM-dd", 0), "2000-02-29");
    assert_eq!(
        format::date(1_709_164_800_000, "yyyy-MM-dd", 0),
        "2024-02-29"
    );
    assert_eq!(format::date(0, "yyyy-MM-dd HH:mm", -1), "1969-12-31 23:59");
    assert_eq!(format::date(0, "'unterminated", 0), "unterminated");
    assert_eq!(format::colorize("a&"), "a&");
    assert_eq!(format::colorize("&"), "&");
    assert_eq!(format::colorize("&&"), "&&");
    assert_eq!(format::colorize("&#"), "&#");
    assert_eq!(format::colorize("§a&#ffffff"), "§a§x§f§f§f§f§f§f");
}
