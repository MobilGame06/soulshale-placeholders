//! `%economy_...%`: balances and currency names of whoever provides the host's economy
//! contract.
//!
//! A balance that is NaN or infinite is a broken provider: the placeholder answers nothing
//! rather than printing `NaN`.

use std::sync::Arc;

use soulshale_plugin::Uuid;

use super::{EconomySource, Reply, Unavailable, after, online_player};
use crate::engine::{Context, Expansion, format};
use crate::settings::Settings;

/// Most fractional digits ever printed.
const MAX_DIGITS: usize = 15;

// Logic shared with the `vault` expansion.

/// The balance of a player; NaN and infinite values are not answers.
pub(super) fn balance(src: &dyn EconomySource, player: Uuid, currency: &str) -> Reply<f64> {
    let value = src.balance(player, currency)?;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(Unavailable)
    }
}

/// Fractional digits to print: the provider's, or the configured default when it has no
/// fixed number.
pub(super) fn digits(src: &dyn EconomySource, settings: &Settings) -> usize {
    match src.fractional_digits() {
        Ok(d) if d >= 0 => usize::try_from(d).unwrap_or(MAX_DIGITS).min(MAX_DIGITS),
        _ => settings.format.number_decimals.min(MAX_DIGITS),
    }
}

/// The amount as a plain number: the provider's digits, trailing zeros removed.
pub(super) fn plain(value: f64, digits: usize) -> String {
    format::trim_zeros(&format::number(value, digits, false))
}

/// The provider's own formatting of an amount.
pub(super) fn formatted(src: &dyn EconomySource, currency: &str, value: f64) -> Reply<String> {
    src.format(currency, value)
}

/// The expansion `economy`.
pub(super) struct EconomyExpansion {
    src: Arc<dyn EconomySource>,
}

impl EconomyExpansion {
    pub(super) fn new(src: Arc<dyn EconomySource>) -> Self {
        Self { src }
    }

    /// A balance placeholder for `currency`: `mode` is "", "fixed", "formatted" or "commas".
    fn balance_text(&self, cx: &Context<'_>, mode: &str, currency: &str) -> Reply<String> {
        let src = self.src.as_ref();
        let player = online_player(cx).ok_or(Unavailable)?;
        let value = balance(src, player, currency)?;
        match mode {
            "" => Ok(plain(value, digits(src, &cx.settings()))),
            "fixed" => Ok(format::number(value, digits(src, &cx.settings()), false)),
            "commas" => Ok(format::number(value, digits(src, &cx.settings()), true)),
            _ => formatted(src, currency, value),
        }
    }

    fn answer(&self, cx: &Context<'_>, params: &str) -> Reply<String> {
        let src = self.src.as_ref();
        let lower = params.to_ascii_lowercase();
        match lower.as_str() {
            "balance" => return self.balance_text(cx, "", ""),
            "balance_fixed" => return self.balance_text(cx, "fixed", ""),
            "balance_formatted" => return self.balance_text(cx, "formatted", ""),
            "balance_commas" => return self.balance_text(cx, "commas", ""),
            "currency" => return src.currency_name("", false),
            "currency_plural" => return src.currency_name("", true),
            "has_account" => {
                let player = online_player(cx).ok_or(Unavailable)?;
                return Ok(cx.bool_text(src.has_account(player)?));
            }
            "name" => return src.name(),
            _ => {}
        }
        // `balance_formatted_<currency>` and friends first, so a currency named
        // "fixed" is still reachable as `balance_fixed_fixed`.
        for mode in ["fixed", "formatted", "commas"] {
            if let Some(currency) = after(params, &format!("balance_{mode}_")) {
                if currency.is_empty() {
                    return Err(Unavailable);
                }
                return self.balance_text(cx, mode, currency);
            }
        }
        if let Some(currency) = after(params, "balance_") {
            if currency.is_empty() {
                return Err(Unavailable);
            }
            return self.balance_text(cx, "", currency);
        }
        if let Some(currency) = after(params, "currency_plural_") {
            return src.currency_name(currency, true);
        }
        if let Some(currency) = after(params, "currency_") {
            return src.currency_name(currency, false);
        }
        Err(Unavailable)
    }
}

impl Expansion for EconomyExpansion {
    fn identifier(&self) -> &str {
        "economy"
    }

    fn author(&self) -> &str {
        "Soulshale"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn description(&self) -> &str {
        "Balances and currencies of the server's economy provider (optional)"
    }

    fn placeholders(&self) -> Vec<String> {
        [
            "balance",
            "balance_fixed",
            "balance_formatted",
            "balance_commas",
            "balance_<currency>",
            "balance_fixed_<currency>",
            "balance_formatted_<currency>",
            "balance_commas_<currency>",
            "currency",
            "currency_plural",
            "currency_<currency>",
            "currency_plural_<currency>",
            "has_account",
            "name",
        ]
        .iter()
        .map(|p| format!("%economy_{p}%"))
        .collect()
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        self.answer(cx, params).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::super::fakes::{FakeEconomy, economy_registry};
    use super::*;

    fn p(fake: &Arc<FakeEconomy>, params: &str) -> Option<String> {
        let (registry, player) = economy_registry(fake.clone());
        registry.value("economy", params, Some(player))
    }

    #[test]
    fn balance_variants() {
        let f = FakeEconomy::new();
        f.set_balance("", 1234567.5);
        assert_eq!(p(&f, "balance").as_deref(), Some("1234567.5"));
        assert_eq!(p(&f, "balance_fixed").as_deref(), Some("1234567.50"));
        assert_eq!(p(&f, "balance_commas").as_deref(), Some("1,234,567.50"));
        assert_eq!(p(&f, "balance_formatted").as_deref(), Some("$1234567.5"));
        assert_eq!(p(&f, "BALANCE").as_deref(), Some("1234567.5"));
    }

    #[test]
    fn digits_come_from_the_contract() {
        let f = FakeEconomy::new();
        f.set_balance("", 10.0);
        f.set_digits(0);
        assert_eq!(p(&f, "balance_fixed").as_deref(), Some("10"));
        f.set_digits(4);
        assert_eq!(p(&f, "balance_fixed").as_deref(), Some("10.0000"));
        assert_eq!(p(&f, "balance").as_deref(), Some("10"));
        // "any": the configured default (2)
        f.set_digits(-1);
        assert_eq!(p(&f, "balance_fixed").as_deref(), Some("10.00"));
        // absurd value is clamped
        f.set_digits(1000);
        assert_eq!(p(&f, "balance_fixed").map(|s| s.len()), Some(3 + 15));
    }

    #[test]
    fn negative_and_zero_balances() {
        let f = FakeEconomy::new();
        f.set_balance("", -1234.5);
        assert_eq!(p(&f, "balance").as_deref(), Some("-1234.5"));
        assert_eq!(p(&f, "balance_commas").as_deref(), Some("-1,234.50"));
        f.set_balance("", -0.0);
        assert_eq!(p(&f, "balance").as_deref(), Some("0"));
        assert_eq!(p(&f, "balance_fixed").as_deref(), Some("0.00"));
        f.set_balance("", -0.001);
        assert_eq!(p(&f, "balance_fixed").as_deref(), Some("0.00"));
    }

    #[test]
    fn nan_and_infinite_balances_are_not_answers() {
        let f = FakeEconomy::new();
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            f.set_balance("", bad);
            for params in [
                "balance",
                "balance_fixed",
                "balance_commas",
                "balance_formatted",
            ] {
                assert_eq!(p(&f, params), None, "{bad} {params}");
            }
        }
    }

    #[test]
    fn huge_balances_format_without_exponent() {
        let f = FakeEconomy::new();
        f.set_balance("", 1e20);
        f.set_digits(2);
        assert_eq!(
            p(&f, "balance_commas").as_deref(),
            Some("100,000,000,000,000,000,000.00")
        );
        assert_eq!(p(&f, "balance").as_deref(), Some("100000000000000000000"));
        f.set_balance("", f64::MAX);
        let out = p(&f, "balance_commas").expect("answers");
        assert!(out.starts_with("179,769,313,486,231,"), "{out}");
        assert!(!out.contains('e'));
    }

    #[test]
    fn currencies() {
        let f = FakeEconomy::new();
        f.set_balance("", 1.0);
        f.set_balance("gems", 5.0);
        f.set_balance("gold coins", 7.0);
        f.set_balance("fixed", 9.0);
        assert_eq!(p(&f, "balance_gems").as_deref(), Some("5"));
        assert_eq!(
            p(&f, "balance_GEMS"),
            None,
            "currency names keep their case"
        );
        assert_eq!(p(&f, "balance_gold coins").as_deref(), Some("7"));
        assert_eq!(p(&f, "balance_fixed_gems").as_deref(), Some("5.00"));
        assert_eq!(p(&f, "balance_commas_gems").as_deref(), Some("5.00"));
        assert_eq!(p(&f, "balance_formatted_gems").as_deref(), Some("$5"));
        assert_eq!(p(&f, "balance_fixed_fixed").as_deref(), Some("9.00"));
        assert_eq!(p(&f, "balance_"), None);
        assert_eq!(
            p(&f, "balance_unknown"),
            None,
            "unknown currency is an error"
        );
    }

    #[test]
    fn currency_names() {
        let f = FakeEconomy::new();
        assert_eq!(p(&f, "currency").as_deref(), Some("Dollar"));
        assert_eq!(p(&f, "currency_plural").as_deref(), Some("Dollars"));
        assert_eq!(p(&f, "currency_gems").as_deref(), Some("gems-one"));
        assert_eq!(p(&f, "currency_plural_gems").as_deref(), Some("gems-many"));
        assert_eq!(p(&f, "name").as_deref(), Some("FakeEco"));
    }

    #[test]
    fn account_check_uses_the_boolean_words() {
        let f = FakeEconomy::new();
        assert_eq!(p(&f, "has_account").as_deref(), Some("yes"));
        f.set_has_account(false);
        assert_eq!(p(&f, "has_account").as_deref(), Some("no"));
    }

    #[test]
    fn no_provider_leaves_the_text() {
        let f = FakeEconomy::unavailable();
        for params in [
            "balance",
            "balance_fixed",
            "balance_formatted",
            "balance_commas",
            "balance_gems",
            "currency",
            "currency_plural",
            "has_account",
            "name",
            "currency_gems",
        ] {
            assert_eq!(p(&f, params), None, "{params}");
        }
    }

    #[test]
    fn provider_errors_leave_the_text() {
        let f = FakeEconomy::new();
        f.set_balance("", 5.0);
        f.fail_format(true);
        assert_eq!(p(&f, "balance_formatted"), None);
        assert_eq!(p(&f, "balance").as_deref(), Some("5"));
        f.fail_format(false);
        f.fail_balance(true);
        assert_eq!(p(&f, "balance"), None);
        assert_eq!(p(&f, "balance_commas"), None);
    }

    #[test]
    fn missing_players_are_never_asked() {
        let f = FakeEconomy::new();
        f.set_balance("", 5.0);
        let (registry, _online) = economy_registry(f.clone());
        let before = f.calls();
        for params in ["balance", "balance_fixed", "balance_gems", "has_account"] {
            assert_eq!(
                registry.value("economy", params, Some(Uuid::from_u128(5))),
                None
            );
            assert_eq!(registry.value("economy", params, None), None);
        }
        assert_eq!(f.calls(), before);
        // currency names need no player
        assert_eq!(
            registry.value("economy", "currency", None).as_deref(),
            Some("Dollar")
        );
    }

    #[test]
    fn unicode_currency_names_work() {
        let f = FakeEconomy::new();
        f.set_balance("Münzen", 3.0);
        assert_eq!(p(&f, "balance_Münzen").as_deref(), Some("3"));
    }
}
