//! Adversarial tests of the services group: odd provider answers pass through as plain text,
//! broken numbers answer nothing, and a missing provider never prints anything.

use super::fakes::{
    FakeEconomy, FakeGroups, FakeProviders, economy_registry, groups_registry, vault_registry,
};

#[test]
fn provider_text_passes_through_unchanged() {
    let nasty = "&a<red>\u{a7}k{player_name}%player_name%\\{x}\n\0\u{1b}[0m";
    let huge = "x".repeat(200_000);
    for text in [nasty, huge.as_str(), "", "\u{1f600}"] {
        let f = FakeGroups::new();
        f.set_player_value("prefix", text);
        f.set_player_value("primary", text);
        let (r, player) = groups_registry(f);
        assert_eq!(
            r.value("groups", "prefix", Some(player)).as_deref(),
            Some(text)
        );
        assert_eq!(
            r.value("groups", "primary", Some(player)).as_deref(),
            Some(text)
        );
    }
}

#[test]
fn provider_text_is_not_resolved_a_second_time() {
    let f = FakeGroups::new();
    f.set_player_value("prefix", "%player_name%{player_name}");
    let (r, player) = groups_registry(f);
    // The host resolves values in one pass: what a provider answers is text.
    assert_eq!(
        r.resolve_all(Some(player), None, "[%groups_prefix%]"),
        "[%player_name%{player_name}]"
    );
}

#[test]
fn broken_balances_answer_nothing() {
    let f = FakeEconomy::new();
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        f.set_balance("", bad);
        let (r, player) = economy_registry(f.clone());
        for p in [
            "balance",
            "balance_fixed",
            "balance_commas",
            "balance_formatted",
        ] {
            assert_eq!(r.value("economy", p, Some(player)), None, "{p} {bad}");
        }
    }
    let (r, player) = vault_registry(FakeGroups::new(), f.clone());
    for p in [
        "eco_balance",
        "eco_balance_fixed",
        "eco_balance_commas",
        "eco_balance_formatted",
    ] {
        assert_eq!(r.value("vault", p, Some(player)), None, "{p}");
    }
}

#[test]
fn extreme_balances_are_bounded_and_never_panic() {
    let f = FakeEconomy::new();
    for v in [f64::MAX, f64::MIN, -0.0, 0.0, 1e300, -1e-300, 5e-324, 1e23] {
        f.set_balance("", v);
        f.set_digits(15);
        let (r, player) = economy_registry(f.clone());
        for p in [
            "balance",
            "balance_fixed",
            "balance_commas",
            "balance_formatted",
        ] {
            if let Some(out) = r.value("economy", p, Some(player)) {
                assert!(out.len() < 1000, "{p} {v}: {}", out.len());
                assert!(
                    !out.contains("NaN") && !out.contains("inf"),
                    "{p} {v}: {out}"
                );
            }
        }
        let (r, player) = vault_registry(FakeGroups::new(), f.clone());
        for p in [
            "eco_balance",
            "eco_balance_fixed",
            "eco_balance_commas",
            "eco_balance_formatted",
        ] {
            if let Some(out) = r.value("vault", p, Some(player)) {
                assert!(out.len() < 1000, "{p} {v}: {}", out.len());
            }
        }
    }
    f.set_balance("", -0.0);
    let (r, player) = economy_registry(f);
    assert_eq!(
        r.value("economy", "balance", Some(player)).as_deref(),
        Some("0")
    );
}

#[test]
fn no_provider_means_the_text_stays() {
    let (r, player) = economy_registry(FakeEconomy::unavailable());
    for p in [
        "balance",
        "currency",
        "name",
        "has_account",
        "balance_x",
        "currency_plural_y",
    ] {
        assert_eq!(r.value("economy", p, Some(player)), None, "{p}");
    }
    let (r, player) = groups_registry(FakeGroups::unavailable());
    for p in [
        "primary", "prefix", "list", "all", "count", "in_admin", "meta_x",
    ] {
        assert_eq!(r.value("groups", p, Some(player)), None, "{p}");
    }
    let (r, player) = vault_registry(FakeGroups::unavailable(), FakeEconomy::unavailable());
    for p in [
        "eco_balance",
        "prefix",
        "group",
        "rank",
        "groups",
        "hasgroup_x",
    ] {
        assert_eq!(r.value("vault", p, Some(player)), None, "{p}");
    }
    let _ = FakeProviders::new();
}

#[test]
fn hostile_parameters_never_panic() {
    let f = FakeGroups::new();
    f.set_groups(&["admin", "Mod"]);
    f.set_all(&["admin", "Mod", "x"]);
    let e = FakeEconomy::new();
    e.set_balance("", 1.0);
    let (r, player) = vault_registry(f.clone(), e.clone());
    let (rg, _) = groups_registry(f);
    let (re, _) = economy_registry(e);
    let big = "_".repeat(10_000);
    let params = [
        "",
        "_",
        "__",
        "in_",
        "list_",
        "all_",
        "meta_",
        "meta__",
        "in_\u{e9}\u{1f600}",
        "list_\0",
        "balance_",
        "balance__",
        "balance_fixed_",
        "currency_",
        "currency_plural_",
        "hasgroup_",
        "inprimarygroup_",
        "group_prefix_",
        "group_suffix_",
        "GROUP_PREFIX_ADMIN",
        "IN_ADMIN",
        big.as_str(),
    ];
    for p in params {
        for id_r in [(&r, "vault"), (&rg, "groups"), (&re, "economy")] {
            let _ = id_r.0.value(id_r.1, p, Some(player));
            let _ = id_r.0.value(id_r.1, p, None);
        }
    }
    assert_eq!(
        rg.value("groups", "IN_admin", Some(player)).as_deref(),
        Some("yes")
    );
    assert_eq!(
        rg.value("groups", "in_ADMIN", Some(player)).as_deref(),
        Some("yes")
    );
    assert_eq!(rg.value("groups", "in_", Some(player)), None);
}
