//! Adversarial tests over every built-in expansion: hostile parameters must never panic, hang
//! or produce unbounded output.

use std::time::{Duration, Instant};

use crate::engine::Registry;
use crate::settings::Settings;
use crate::snapshot::{PlayerData, Snapshot};
use soulshale_plugin::Uuid;

fn full_registry() -> Registry {
    let settings = Settings::default();
    let snapshot = Snapshot::new();
    let r = Registry::new(settings.clone(), snapshot.clone());
    r.set_error_log(std::sync::Arc::new(|_| {}));
    super::register_all(&r, &settings, &snapshot);
    for (n, name) in [(1u128, "Steve"), (2, "Alex")] {
        let mut p = PlayerData::new(Uuid::from_u128(n), name, 0);
        p.world = Some("World".to_owned());
        snapshot.upsert_player(p);
    }
    r
}

fn hostile_params() -> Vec<String> {
    let mut v: Vec<String> = [
        "",
        "_",
        "__",
        "___",
        "a_",
        "_a",
        "NAME",
        "Name_",
        "%",
        "%%",
        "{}",
        "{",
        "}",
        "\\",
        "\\%",
        "\0",
        "a\0b",
        "\u{1b}[31m",
        "\u{202e}",
        "\n\r\t",
        "\u{e9}\u{1f600}\u{200d}\u{1f468}",
        "-1",
        "-0",
        "0",
        "1e999",
        "-1e999",
        "nan",
        "inf",
        "9223372036854775807",
        "-9223372036854775808",
        "18446744073709551615",
        "99999999999999999999999999",
        "1:2:3",
        ":",
        ",,,,,",
        "1_2_3_4_5_6_7_8_9",
        "bar_50_c:\u{e9}_l:256",
        "bar_NaN",
        "bar_1_m:0",
        "bar_1_m:-1",
        "bar_1_l:100000",
        "bar_-5",
        "bar_1e999",
        "pad_left_4096__x",
        "pad_left_99999999999999999999_x_y",
        "pad_left_18446744073709551615_x_y",
        "pad_right_4097_x_y",
        "repeat_18446744073709551615_ab",
        "repeat_4096_ab",
        "repeat_99999999_ab",
        "repeat_9999999999999999999999_ab",
        "substring_-1_x",
        "substring_0_18446744073709551615_x\u{e9}y",
        "substring_18446744073709551615_0_x",
        "substring_1_2_\u{e9}\u{e9}\u{e9}",
        "substring_1:2_\u{e9}\u{e9}\u{e9}",
        "9^9^9^9",
        "0^0",
        "-0",
        "1e999*0",
        "5%0",
        "-5%3",
        "-7%-3",
        "0%5",
        "2_9^9^9^9",
        "15_1/3",
        "99_1/3",
        "99999999999999999999_1",
        "chance_nan",
        "chance_-1e999",
        "decimal_1_0",
        "decimal_5_1_99999",
        "5_1",
        "-9223372036854775808_9223372036854775807",
        "9223372036854775807_-9223372036854775808",
        "1,2,3",
        ",",
        "equals_input:a_matcher:b",
        "input:_matcher:",
        "ranged_input:5_matcher:..",
        "ranged_input:5_matcher:9223372036854775807..-1e999",
        "input:input:_matcher:matcher:_ifmatch:ifmatch:_else:else:",
        "list,online,,99999999999,name",
        "list,,,,",
        "entry,online,-1,name",
        "entry,online,18446744073709551615,name",
        "nearby:1e999",
        "Steve_player_name",
        "Steve_parseother_Steve_parseother_Steve_player_name",
        "unsafe_Steve_player_name",
        "unsafe_",
        "_player_name",
        "00000000-0000-0000-0000-000000000001_player_name",
        "number_format_1e999",
        "number_format_de:#,##0.00_1234.5",
        "number_format_:",
        "number_format_de:#########################,###0.00000000000000000000000000_1",
        "number_from:hours_to:ticks_9223372036854775807",
        "number_from:weeks_to:nanoseconds_9223372036854775807",
        "number_shorten_1e300",
        "number_shorten_99_1234",
        "number_round_99_1e300",
        "number_time_9223372036854775807",
        "number_time_-9223372036854775808",
        "time_weeks_1e18",
        "clock_1e300",
        "clock_-9223372036854775808",
        "roman_0",
        "roman_3999",
        "ordinal_-9223372036854775808",
        "ordinal_1e300",
        "text_substring_18446744073709551615_x",
        "text_substring_:18446744073709551615_x",
        "text_replace_a_b",
        "text_capitalize_",
        "text_capitalize_words_",
        "text_capitalize_first_",
        "text_title_\u{df}\u{130}",
        "text_uppercase_\u{df}",
        "text_length_\u{1f600}",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect();
    v.push("x".repeat(10 * 1024));
    v.push("_".repeat(10 * 1024));
    v.push("(".repeat(10 * 1024));
    v.push("{".repeat(10 * 1024));
    v.push("%".repeat(10 * 1024));
    v.push(format!("{}1{}", "(".repeat(5000), ")".repeat(5000)));
    v.push("-".repeat(10 * 1024));
    v.push("+-".repeat(5000));
    v.push("^".repeat(5000));
    v.push("2^".repeat(5000));
    v.push("sqrt(".repeat(2000));
    v.push("\u{e9}".repeat(10 * 1024));
    v.push(format!("string_repeat_4096_{}", "x".repeat(10 * 1024)));
    v.push(format!("replace_a_aaaa_{}", "a".repeat(10 * 1024)));
    v.push(format!("string_replace_a_aaaa_{}", "a".repeat(10 * 1024)));
    v.push(format!("input:{}_matcher:x", "x".repeat(10 * 1024)));
    v.push(format!("bar_50_c:{}", "x".repeat(10 * 1024)));
    v
}

/// The namespaces plus every prefix a placeholder may carry.
fn prefixes() -> Vec<&'static str> {
    vec![
        "",
        "math_",
        "formatter_",
        "string_",
        "progress_",
        "changeoutput_",
        "random_",
        "player_",
        "server_",
        "world_",
        "time_",
        "custom_",
        "parseother_",
        "playerlist_",
        "rel_",
        "groups_",
        "economy_",
    ]
}

#[test]
fn hostile_parameters_never_panic_or_explode() {
    let r = full_registry();
    let ids: Vec<String> = r.list().iter().map(|i| i.identifier.clone()).collect();
    let params = hostile_params();
    let started = Instant::now();
    for id in &ids {
        for p in &params {
            for player in [None, Some(Uuid::from_u128(1))] {
                let t = Instant::now();
                let out = r.value(id, p, player);
                let spent = t.elapsed();
                assert!(
                    spent < Duration::from_secs(2),
                    "{id} {:?} took {spent:?}",
                    &p[..p.len().min(60)]
                );
                if let Some(out) = out {
                    assert!(
                        out.len() <= 200_000,
                        "{id} {:?} produced {} bytes",
                        &p[..p.len().min(60)],
                        out.len()
                    );
                }
            }
        }
    }
    for pre in prefixes() {
        for p in &params {
            let text = format!("%{pre}{p}%");
            let t = Instant::now();
            let out = r.resolve_all(Some(Uuid::from_u128(1)), Some(Uuid::from_u128(2)), &text);
            if t.elapsed() > Duration::from_millis(100) {
                eprintln!("slow {:?} {:?}", t.elapsed(), &text[..text.len().min(50)]);
            }
            assert!(
                t.elapsed() < Duration::from_secs(3),
                "{pre}{:?}",
                &p[..p.len().min(60)]
            );
            assert!(out.len() < 2_000_000);
            let text = format!("{{{pre}{p}}}");
            let _ = r.resolve_all(None, None, &text);
        }
    }
    eprintln!("hammer took {:?}", started.elapsed());
}

// ---- documented examples (docs/ref/*.md) ----

fn table(r: &Registry, player: Option<u128>, rows: &[(&str, Option<&str>)]) {
    let mut bad = Vec::new();
    for (ph, want) in rows {
        let (id, params) = ph.split_once('_').unwrap_or((ph, ""));
        let got = r.value(id, params, player.map(Uuid::from_u128));
        if got.as_deref() != *want {
            bad.push(format!("{ph}: want {want:?} got {got:?}"));
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

#[test]
fn util_docs_examples() {
    let r = super::util::testing::registry();
    table(
        &r,
        None,
        &[
            ("math_1/3", Some("0.333")),
            ("math_0.5+0.5", Some("1")),
            ("math_2_5", Some("5.00")),
            ("math_0_2.5", Some("3")),
            ("math_0:floor_2.9", Some("2")),
            ("math_:floor_2.9", Some("2.9")),
            ("math_3_1+1", Some("2.000")),
            ("math_2+2", Some("4")),
            ("math_2^3^2", Some("512")),
            ("math_-2^2", Some("-4")),
            ("math_2^-1", Some("0.5")),
            ("math_-10%4", Some("-2")),
            ("math_1/0", Some("Division by zero")),
            ("math_0^-1", Some("Division by zero")),
            ("math_mod(1,0)", Some("Division by zero")),
            ("math_5%0", Some("Division by zero")),
            ("math_sqrt(-1)", Some("NaN")),
            ("math_ln(-1)", Some("NaN")),
            ("math_1e308*10", Some("Infinity")),
            ("math_-1e308*10", Some("-Infinity")),
            ("math_ln(0)", Some("-Infinity")),
            ("math_1+", Some("Invalid expression")),
            ("math_", None),
            ("math_mod(-1,3)", Some("2")),
            ("math_PI", Some("3.142")),
            ("math_ABS(-2)", Some("2")),
            ("math_0^0", Some("1")),
            ("math_-0", Some("0")),
            ("math_0_-0.4", Some("0")),
            ("formatter_number_format_1234567.891", Some("1,234,567.89")),
            (
                "formatter_number_format_de:#,##0.00_1234.5",
                Some("1.234,50"),
            ),
            ("formatter_number_from:hours_to:minutes_2", Some("120")),
            ("formatter_number_round_2.5", Some("3")),
            ("formatter_number_round_2_3.14159", Some("3.14")),
            ("formatter_number_round_2_3", Some("3.00")),
            ("formatter_number_round_:floor_2.9", Some("2")),
            ("formatter_number_shorten_1234", Some("1.2k")),
            ("formatter_number_shorten_2500000", Some("2.5m")),
            ("formatter_number_shorten_999999", Some("1m")),
            ("formatter_number_shorten_2_1234", Some("1.23k")),
            ("formatter_number_time_93784", Some("1d 2h 3m 4s")),
            ("formatter_time_0", Some("0s")),
            ("formatter_number_time_-61", Some("-1m 1s")),
            ("formatter_clock_75", Some("01:15")),
            ("formatter_clock_3725", Some("1:02:05")),
            ("formatter_roman_3999", Some("MMMCMXCIX")),
            ("formatter_roman_0", None),
            ("formatter_roman_4000", None),
            ("formatter_ordinal_1", Some("1st")),
            ("formatter_ordinal_2", Some("2nd")),
            ("formatter_ordinal_3", Some("3rd")),
            ("formatter_ordinal_4", Some("4th")),
            ("formatter_ordinal_11", Some("11th")),
            ("formatter_ordinal_12", Some("12th")),
            ("formatter_ordinal_13", Some("13th")),
            ("formatter_ordinal_21", Some("21st")),
            ("formatter_ordinal_-1", Some("-1st")),
            ("formatter_text_uppercase_a_b", Some("A_B")),
            ("formatter_text_length_\u{e9}\u{e9}", Some("2")),
            ("formatter_text_capitalize_hello world", Some("Hello world")),
            (
                "formatter_text_capitalize_words_hello WORLD",
                Some("Hello WORLD"),
            ),
            (
                "formatter_text_capitalize_fully_hello WORLD",
                Some("Hello World"),
            ),
            ("formatter_text_title_hello-wORLD x", Some("Hello-World X")),
            ("formatter_text_replace_a_b_banana", Some("bbnbnb")),
            ("formatter_text_replace_a__banana", Some("bnn")),
            ("formatter_text_replace__b_banana", None),
            ("formatter_text_replace_<underscore>_-_a_b", Some("a-b")),
            ("formatter_text_substring_0:3_abcdef", Some("abc")),
            ("formatter_text_substring_2_abcdef", Some("cdef")),
            ("formatter_text_substring_2:_abcdef", Some("cdef")),
            ("formatter_text_substring_:2_abcdef", Some("ab")),
            ("formatter_text_substring_-1_abcdef", None),
            ("formatter_text_substring_x_abcdef", None),
            (
                "formatter_text_substring_1:99_\u{e9}\u{e9}\u{e9}",
                Some("\u{e9}\u{e9}"),
            ),
            ("string_length", Some("0")),
            ("string_length_h\u{e9}llo", Some("5")),
            ("string_substring_1_3_abcdef", Some("bc")),
            ("string_substring_3_1_abcdef", Some("")),
            ("string_substring_0_99_abc", Some("abc")),
            ("string_replace_a_b_banana", Some("bbnbnb")),
            ("string_replace_a__banana", Some("bnn")),
            ("string_replace__b_banana", None),
            ("string_contains_an_banana", Some("yes")),
            ("string_contains_AN_banana", Some("no")),
            ("string_starts_with_ba_banana", Some("yes")),
            ("string_ends_with_na_banana", Some("yes")),
            ("string_index_of_n_banana", Some("2")),
            ("string_index_of_z_banana", Some("-1")),
            ("string_last_index_of_n_banana", Some("4")),
            ("string_count_an_banana", Some("2")),
            ("string_count__banana", None),
            ("string_reverse_abc", Some("cba")),
            ("string_trim_  a b  ", Some("a b")),
            ("string_upper_a_b", Some("A_B")),
            ("string_lower_A_B", Some("a_b")),
            ("string_pad_left_5_0_42", Some("00042")),
            ("string_pad_right_5_._42", Some("42...")),
            ("string_pad_left_5__42", Some("   42")),
            ("string_pad_left_1_0_42", Some("42")),
            ("string_pad_left_4097_0_42", None),
            ("string_repeat_3_ab", Some("ababab")),
            ("string_repeat_3_", Some("")),
            ("string_repeat_4097_a", None),
            ("string_split_,_1_a,b,c", Some("b")),
            ("string_split_,_9_a,b,c", Some("")),
            ("string_split__0_abc", None),
            ("progress_bar_55", Some("&a|||||&e|&c||||")),
            ("progress_bar_0", Some("&c||||||||||")),
            ("progress_bar_100", Some("&a||||||||||")),
            ("progress_bar_150", Some("&a||||||||||")),
            ("progress_bar_-5", Some("&c||||||||||")),
            ("progress_percent_45", Some("45")),
            ("progress_percentage_45", Some("45%")),
            ("progress_fraction_45", Some("0.45")),
            ("progress_percent_50_m:200", Some("25")),
            ("progress_percent_1_m:0", None),
            (
                "changeoutput_>=_input:12_matcher:10_ifmatch:A_else:B",
                Some("A"),
            ),
            (
                "changeoutput_>=_input:2_matcher:10_ifmatch:A_else:B",
                Some("B"),
            ),
            ("changeoutput_input:a_matcher:a_ifmatch:y_else:n", Some("y")),
            (
                "changeoutput_ranged_input:7_matcher:5..9_ifmatch:y_else:n",
                Some("y"),
            ),
            (
                "changeoutput_ranged_input:7_matcher:..5_ifmatch:y_else:n",
                Some("n"),
            ),
            ("changeoutput_>=_input:x_matcher:10_ifmatch:A_else:B", None),
            (
                "changeoutput_>=_input:x_matcher:10_ifmatch:A_else:B_matcherror:E",
                Some("E"),
            ),
            (
                "changeoutput_regex_input:x_matcher:x_ifmatch:A_else:B",
                None,
            ),
            (
                "changeoutput_ignorecase_input:ABC_matcher:abc_ifmatch:A_else:B",
                Some("A"),
            ),
            (
                "changeoutput_ignorecolor_input:&aabc_matcher:abc_ifmatch:A_else:B",
                Some("A"),
            ),
            (
                "changeoutput_input:a_b_matcher:a_b_ifmatch:y_else:n",
                Some("y"),
            ),
            ("changeoutput_input:a_matcher:b", Some("")),
            ("random_5_5", Some("5")),
            ("random_9_9", Some("9")),
            ("random_a,a,a", Some("a")),
            ("random_chance_100", Some("yes")),
            ("random_chance_0", Some("no")),
            ("random_chance_-5", Some("no")),
            ("random_decimal_1_1", Some("1.00")),
            ("random_decimal_1_1_0", Some("1")),
        ],
    );
}

#[test]
fn replace_cannot_allocate_gigabytes() {
    let big = "a".repeat(40_000);
    let t = Instant::now();
    for id in ["string", "formatter"] {
        let params = if id == "string" {
            format!("replace_a_{big}_{big}")
        } else {
            format!("text_replace_a_{big}_{big}")
        };
        assert_eq!(super::util::testing::get(id, &params), None);
    }
    assert!(t.elapsed() < Duration::from_secs(2));
    // The documented aliases work in the formatter too.
    assert_eq!(
        super::util::testing::get("formatter", "text_replace_<underscore>_-_a_b").as_deref(),
        Some("a-b")
    );
}

#[test]
fn game_docs_examples() {
    use super::game::testing::{registry, val};
    let r = registry();
    let rows: &[(&str, Option<&str>)] = &[
        ("player_name", Some("Steve")),
        ("player_NAME", Some("Steve")),
        ("player_uuid", Some("00000000-0000-0000-0000-000000000001")),
        ("player_online", Some("yes")),
        ("player_ping", Some("42")),
        ("player_ping_Alex", Some("0")),
        ("player_colored_ping", Some("&a42")),
        ("player_gamemode", Some("creative")),
        ("player_gamemode_id", Some("1")),
        ("player_world", Some("World")),
        ("player_world_type", Some("normal")),
        ("player_dimension", Some("minecraft:overworld")),
        ("player_x", Some("10")),
        ("player_x_rounded", Some("11")),
        ("player_x_exact", Some("10.70")),
        ("player_yaw", Some("90.00")),
        ("player_direction_short", Some("W")),
        ("player_is_op", Some("yes")),
        ("player_op_level", Some("4")),
        ("player_locale", Some("de_de")),
        ("player_locale_short", Some("de")),
        ("player_locale_country", Some("DE")),
        ("player_name_", None),
        ("player_", None),
        ("server_online", Some("2")),
        ("server_max_players", Some("20")),
        ("server_tps", Some("19.88")),
        ("server_tps_colored", Some("&a19.88")),
        ("server_mspt", Some("12.35")),
        ("server_tick", Some("123456")),
        ("server_tick_rate", Some("20.00")),
        ("server_online_*Welt_Nether*", Some("1")),
        ("server_online_", None),
        ("world_total", Some("3")),
        ("world_list", Some("World, Welt_Nether, \u{dc}berwelt")),
        ("world_name", Some("World")),
        ("world_name_world", Some("World")),
        ("world_exists_nope", Some("no")),
        ("world_time", Some("6000")),
        ("world_time_*Welt_Nether*", Some("18000")),
        ("world_time_24_World", Some("12:00")),
        ("world_time_12_World", Some("12:00 PM")),
        ("world_players_", None),
        ("world_weather_World", Some("rain")),
        ("world_environment_*Welt_Nether*", Some("nether")),
        (
            "world_dimension_*Welt_Nether*",
            Some("minecraft:the_nether"),
        ),
        ("world_is_day_World", Some("yes")),
        ("time_offset", Some("+00:00")),
        ("time_qrz", None),
        ("time_", None),
    ];
    let mut bad = Vec::new();
    for (ph, want) in rows {
        let got = val(&r, ph, Some(1));
        if got.as_deref() != *want {
            bad.push(format!("{ph}: want {want:?} got {got:?}"));
        }
    }
    assert!(bad.is_empty(), "\n{}", bad.join("\n"));
}

/// The documentation and the registered placeholders must agree: the counts of README and
/// `docs/PLACEHOLDERS.md` and one
/// table row per registered placeholder.
mod docs_match_registry {
    use std::collections::BTreeMap;

    use crate::settings::Settings;
    use crate::snapshot::Snapshot;

    const README: &str = include_str!("../../README.md");
    const INDEX: &str = include_str!("../../docs/PLACEHOLDERS.md");
    const REFS: [&str; 4] = [
        include_str!("../../docs/ref/game.md"),
        include_str!("../../docs/ref/util.md"),
        include_str!("../../docs/ref/data.md"),
        include_str!("../../docs/ref/services.md"),
    ];

    /// Namespace to its listed placeholders, for the built-ins.
    fn registered() -> BTreeMap<String, Vec<String>> {
        super::super::all(&Settings::default(), &Snapshot::new())
            .iter()
            .map(|e| (e.identifier().to_owned(), e.placeholders()))
            .collect()
    }

    /// `| \`ns\` | ... | N | ...` rows: namespace to N (the first all-digit cell).
    fn table_counts(doc: &str) -> BTreeMap<String, usize> {
        let mut out = BTreeMap::new();
        for line in doc.lines().filter(|l| l.starts_with('|')) {
            let cells: Vec<&str> = line.split('|').map(str::trim).collect();
            let Some(ns) = cells
                .iter()
                .find_map(|c| c.strip_prefix('`')?.strip_suffix('`'))
            else {
                continue;
            };
            if ns.contains(['%', ' ']) {
                continue;
            }
            if let Some(n) = cells.iter().find_map(|c| c.parse::<usize>().ok()) {
                out.insert(ns.to_owned(), n);
            }
        }
        out
    }

    #[test]
    fn the_counts_in_the_readme_and_the_index_match() {
        let reg = registered();
        assert_eq!(reg.len(), 17, "number of built-in namespaces");
        let total: usize = reg.values().map(Vec::len).sum();
        for (name, doc) in [("README", README), ("PLACEHOLDERS", INDEX)] {
            let counts = table_counts(doc);
            for (ns, list) in &reg {
                if ns == "custom" {
                    continue;
                }
                assert_eq!(counts.get(ns), Some(&list.len()), "{name}: `{ns}`");
            }
            assert!(
                doc.contains(&format!("{total} listed placeholders")),
                "{name}: total {total}"
            );
        }
    }

    #[test]
    fn every_registered_placeholder_has_a_row_in_the_reference() {
        let reg = registered();
        // Table cells escape `|` as `\|`; a row may add `_colored` to the name.
        let docs = REFS.join("\n").replace("\\|", "|");
        let missing: Vec<&String> = reg
            .values()
            .flatten()
            .filter(|p| !docs.contains(p.trim_end_matches('%')))
            .collect();
        assert!(missing.is_empty(), "not in docs/ref: {missing:?}");
    }
}
