//! Adversarial tests of the data group: hostile config entries, conditions with odd numbers
//! and quoted operators, recursion, name lookups and the two-player placeholders.

use std::time::{Duration, Instant};

use super::testutil::{add_player, registry, uuid};

fn run(config: &str, text: &str) -> String {
    registry(config).resolve_all(Some(uuid(1)), None, text)
}

fn cond(if_text: &str) -> String {
    format!(
        "[[custom.placeholder]]\nid = \"c\"\ntype = \"conditional\"\nelse = \"N\"\n\
         [[custom.placeholder.rules]]\nif = '''{if_text}'''\nthen = \"Y\"\n"
    )
}

#[test]
fn operators_inside_quotes_are_text() {
    for (condition, want) in [
        (r#""a == b" == "a == b""#, "Y"),
        (r#""a == b" != "a == b""#, "N"),
        (r#""x > y" contains ">""#, "Y"),
        (r#""x > y" contains "z""#, "N"),
        (r#""a != b" startswith "a""#, "Y"),
        (r#"{player_name} == "Steve == Steve""#, "N"),
        (r#""Steve == Steve" == "Steve == Steve""#, "Y"),
        (r#""a  b" == "a  b""#, "Y"),
        (r#""" == """#, "Y"),
        // An unbalanced quote falls back to the first operator.
        (r#"a" == a""#, "Y"),
        (r#"{player_name} == Steve"#, "Y"),
        (r#"{player_name} CONTAINS tev"#, "Y"),
        (r#"{player_name} contains TEV"#, "N"),
    ] {
        assert_eq!(run(&cond(condition), "%custom_c%"), want, "{condition}");
    }
}

#[test]
fn unparseable_numbers_never_compare_as_numbers() {
    for (condition, want) in [
        ("nan == nan", "Y"),
        ("nan > 1", "N"),
        ("inf > 1", "N"),
        ("1e999 > 1", "N"),
        ("1e999 == 1e999", "Y"),
        ("-0 == 0", "Y"),
        ("0x10 == 16", "N"),
        ("1_000 > 5", "N"),
        ("+5 == 5", "Y"),
        (" 5 == 5.0", "Y"),
        ("9007199254740993 == 9007199254740992", "Y"),
        ("abc > abd", "N"),
        ("abc < abd", "N"),
        ("TRUE", "Y"),
        ("!false", "Y"),
        ("!maybe", "Y"),
        ("maybe", "N"),
    ] {
        assert_eq!(run(&cond(condition), "%custom_c%"), want, "{condition}");
    }
}

#[test]
fn bad_entries_are_skipped_and_the_rest_works() {
    let config = r#"
        [[custom.placeholder]]
        id = "ok"
        value = "fine"
        [[custom.placeholder]]
        id = "OK"
        value = "second"
        [[custom.placeholder]]
        id = "a_b"
        value = "underscore"
        [[custom.placeholder]]
        id = "count"
        value = "named like an argument"
        [[custom.placeholder]]
        id = ""
        value = "empty id"
        [[custom.placeholder]]
        id = "Caf\u00e9"
        value = "unicode id"
        [[custom.placeholder]]
        id = "x%y"
        value = "percent"
        [[custom.placeholder]]
        id = "lst"
        type = "list"
        values = ["a", "b"]
        [[custom.placeholder]]
        id = "huge"
        type = "list"
        values = []
        [[custom.placeholder]]
        id = "nanned"
        type = "list"
        interval_ms = 1
        values = ["a"]
    "#;
    let r = registry(config);
    let out = |t: &str| r.resolve_all(Some(uuid(1)), None, t);
    assert_eq!(out("%custom_ok%"), "fine");
    assert_eq!(out("%custom_OK%"), "fine");
    assert_eq!(out("%custom_a_b%"), "%custom_a_b%");
    assert_eq!(out("%custom_count%"), "named like an argument");
    assert_eq!(out("%custom_lst_count%"), "2");
    // `count` as an id does not shadow a list's `count` argument and vice versa.
    assert_eq!(out("%custom_lst_2%"), "b");
    assert_eq!(out("%custom_huge%"), "%custom_huge%");
    assert_eq!(out("%custom_nanned%"), "%custom_nanned%");
    assert_eq!(out("%custom_%"), "%custom_%");
    assert_eq!(out("%custom%"), "%custom%");
}

#[test]
fn limits_are_enforced_at_load() {
    let values: Vec<String> = (0..257).map(|i| format!("\"v{i}\"")).collect();
    let config = format!(
        "[[custom.placeholder]]\nid = \"many\"\ntype = \"list\"\nvalues = [{}]\n\
         [[custom.placeholder]]\nid = \"long\"\nvalue = \"{}\"\n\
         [[custom.placeholder]]\nid = \"okay\"\nvalue = \"{}\"\n",
        values.join(","),
        "x".repeat(4097),
        "x".repeat(4096)
    );
    let r = registry(&config);
    let out = |t: &str| r.resolve_all(Some(uuid(1)), None, t);
    assert_eq!(out("%custom_many%"), "%custom_many%");
    assert_eq!(out("%custom_long%"), "%custom_long%");
    assert_eq!(out("%custom_okay%").len(), 4096);
}

#[test]
fn self_reference_and_mutual_recursion_terminate_quickly() {
    let config = r#"
        [[custom.placeholder]]
        id = "me"
        value = "[%custom_me%]"
        [[custom.placeholder]]
        id = "a"
        value = "A%custom_b%"
        [[custom.placeholder]]
        id = "b"
        value = "B%custom_a%"
        [[custom.placeholder]]
        id = "bracket"
        value = "{custom_bracket}"
        [[custom.placeholder]]
        id = "cond"
        type = "conditional"
        else = "%custom_cond%"
        [[custom.placeholder.rules]]
        if = "%custom_cond% == x"
        then = "%custom_cond%"
    "#;
    let r = registry(config);
    let t = Instant::now();
    for text in [
        "%custom_me%",
        "%custom_a%",
        "%custom_b%",
        "%custom_bracket%",
        "{custom_bracket}",
        "%custom_cond%",
    ] {
        let out = r.resolve_all(Some(uuid(1)), None, text);
        assert!(out.len() < 4096, "{text}: {out}");
    }
    assert!(t.elapsed() < Duration::from_secs(2));
}

#[test]
fn fan_out_recursion_stays_cheap() {
    // Each level repeats the next one 100 times; the depth limit must keep this bounded.
    let ten = |next: &str| next.repeat(100);
    let config = format!(
        "[[custom.placeholder]]\nid = \"l0\"\nvalue = \"{}\"\n\
         [[custom.placeholder]]\nid = \"l1\"\nvalue = \"{}\"\n\
         [[custom.placeholder]]\nid = \"l2\"\nvalue = \"{}\"\n\
         [[custom.placeholder]]\nid = \"l3\"\nvalue = \"{}\"\n\
         [[custom.placeholder]]\nid = \"l4\"\nvalue = \"\"\n",
        ten("%custom_l1%"),
        ten("%custom_l2%"),
        ten("%custom_l3%"),
        ten("%custom_l4%")
    );
    let r = registry(&config);
    let t = Instant::now();
    let out = r.resolve_all(Some(uuid(1)), None, "%custom_l0%");
    assert!(out.len() <= 64 * 1024 + 8);
    assert!(
        t.elapsed() < Duration::from_secs(5),
        "took {:?}",
        t.elapsed()
    );
}

#[test]
fn parseother_prefers_the_first_split_that_resolves() {
    let r = registry("");
    add_player(&r, 3, "Dark", "w", 0.0, 0.0);
    add_player(&r, 4, "Dark_Knight", "w", 0.0, 0.0);
    add_player(&r, 5, "player", "w", 0.0, 0.0);
    let out = |t: &str| r.resolve_all(Some(uuid(1)), None, t);
    assert_eq!(out("%parseother_Dark_player_name%"), "Dark");
    assert_eq!(out("%parseother_Dark_Knight_player_name%"), "Dark_Knight");
    assert_eq!(out("%parseother_dark_knight_player_name%"), "Dark_Knight");
    assert_eq!(out("%parseother_player_player_name%"), "player");
    for hostile in [
        "%parseother_%",
        "%parseother__%",
        "%parseother_Steve_%",
        "%parseother_Steve__player_name%",
        "%parseother_Steve_player_name_%",
        "%parseother_Steve_%player_name%%",
        "%parseother_\u{e9}_player_name%",
        "%parseother_Steve_player_name\0%",
    ] {
        let _ = out(hostile);
    }
    let long = format!("%parseother_{}_player_name%", "a".repeat(2000));
    assert_eq!(out(&long), long);
}

#[test]
fn playerlist_limits_and_odd_input() {
    let r = registry("");
    for n in 10..60u128 {
        add_player(&r, n, &format!("P{n}"), "w", 0.0, 0.0);
    }
    let out = |t: &str| r.resolve_all(Some(uuid(1)), None, t);
    assert_eq!(out("%playerlist_amount%"), "52");
    assert_eq!(out("%playerlist_list,online,|,0%"), "");
    assert_eq!(out("%playerlist_list,online,|,1%"), "Alex");
    let huge_limit = out("%playerlist_list,online,|,99999999999999999999999%");
    assert_eq!(
        huge_limit,
        "%playerlist_list,online,|,99999999999999999999999%"
    );
    assert_eq!(
        out("%playerlist_list,online,|,18446744073709551615%")
            .split('|')
            .count(),
        52
    );
    assert_eq!(
        out("%playerlist_entry,online,0%"),
        "%playerlist_entry,online,0%"
    );
    assert_eq!(out("%playerlist_entry,online,53%"), "");
    assert_eq!(
        out("%playerlist_entry,online,-1%"),
        "%playerlist_entry,online,-1%"
    );
    assert_eq!(out("%playerlist_has,online,steve%"), "yes");
    assert_eq!(out("%playerlist_has,online,%"), "%playerlist_has,online,%");
    let sep = "x".repeat(65);
    let text = format!("%playerlist_list,online,{sep}%");
    assert_eq!(out(&text), text);
    assert_eq!(
        out("%playerlist_list,nearby:1e999%"),
        "%playerlist_list,nearby:1e999%"
    );
    assert_eq!(
        out("%playerlist_list,nearby:nan%"),
        "%playerlist_list,nearby:nan%"
    );
    assert_eq!(
        out("%playerlist_list,nearby:-1%"),
        "%playerlist_list,nearby:-1%"
    );
}

#[test]
fn rel_with_the_same_player_and_odd_coordinates() {
    let r = registry("");
    let both = |t: &str| r.resolve_all(Some(uuid(1)), Some(uuid(1)), t);
    assert_eq!(both("%rel_distance%"), "0.00");
    assert_eq!(both("%rel_distance_blocks%"), "0");
    assert_eq!(both("%rel_ping_diff%"), "0");
    assert_eq!(both("%rel_same_world%"), "yes");
    assert_eq!(both("%rel_same_gamemode%"), "yes");
    assert_eq!(
        both("%rel_player_name%%rel_other_player_name%"),
        "SteveSteve"
    );
    // Coordinates that are not numbers never print `NaN` or crash.
    r.snapshot().update_player(uuid(2), |p| {
        p.x = f64::NAN;
        p.z = f64::INFINITY;
    });
    let pair = |t: &str| r.resolve_all(Some(uuid(1)), Some(uuid(2)), t);
    for t in [
        "%rel_distance%",
        "%rel_distance_blocks%",
        "%rel_distance_3%",
    ] {
        let out = pair(t);
        assert!(out.len() < 400, "{t}: {out}");
    }
    assert_eq!(pair("%rel_distance_11%"), "%rel_distance_11%");
    assert_eq!(pair("%rel_rel_player_name%"), "%rel_rel_player_name%");
    assert_eq!(pair("%rel_%"), "%rel_%");
    assert_eq!(pair("%rel_other_%"), "%rel_other_%");
    // One player only: the built-ins need both.
    assert_eq!(
        r.resolve_all(Some(uuid(1)), None, "%rel_distance%"),
        "%rel_distance%"
    );
}
