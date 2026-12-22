//! `%random_...%`: random numbers and choices.
//!
//! * `<min>_<max>`: an integer from `min` to `max`, both included (swapped if reversed);
//! * `<a>,<b>,<c>`: one of the comma separated items (items may be empty and may contain `_`);
//! * `decimal_<min>_<max>[_<decimals>]`: a decimal number (2 places by default, 0 to 10);
//! * `chance_<percent>`: the configured yes / no word, yes with that probability.
//!
//! A small xorshift generator, seeded from the clock. [`Random::with_seed`] makes it
//! deterministic for tests. This is not a source of secure randomness.

use std::sync::Mutex;

use super::{parse_num, strip_op};
use crate::engine::{Context, Expansion, format};

/// The `random` expansion.
pub struct Random {
    state: Mutex<u64>,
}

impl Random {
    /// A generator seeded from the clock and the process.
    pub fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        let marker = 0u8;
        let address = std::ptr::addr_of!(marker) as usize as u64;
        Self::with_seed(nanos ^ address.rotate_left(32) ^ u64::from(std::process::id()))
    }

    /// A generator with a fixed seed: the same seed gives the same answers.
    pub fn with_seed(seed: u64) -> Self {
        Self {
            state: Mutex::new(splitmix(seed) | 1),
        }
    }

    /// The next 64 random bits (xorshift64*).
    pub fn next_u64(&self) -> u64 {
        let mut guard = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let mut x = *guard;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        *guard = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A uniform value in `0.0..1.0`.
    pub fn next_f64(&self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// An integer in `min..=max` (swapped when reversed).
    pub fn range(&self, min: i64, max: i64) -> i64 {
        let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
        let span = (i128::from(hi) - i128::from(lo) + 1) as u128;
        let r = u128::from(self.next_u64());
        let offset = if span > u128::from(u64::MAX) {
            r
        } else {
            r % span
        };
        (i128::from(lo) + offset as i128) as i64
    }

    /// The answer for `params`; `yes_no` turns booleans into the configured words.
    pub fn answer(&self, params: &str, yes_no: impl Fn(bool) -> String) -> Option<String> {
        if let Some(rest) = strip_op(params, "decimal") {
            let parts: Vec<&str> = rest.split('_').collect();
            if !(2..=3).contains(&parts.len()) {
                return None;
            }
            let (a, b) = (parse_num(parts[0])?, parse_num(parts[1])?);
            let places = match parts.get(2) {
                Some(p) => p.trim().parse::<usize>().ok().filter(|p| *p <= 10)?,
                None => 2,
            };
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            let v = lo + (hi - lo) * self.next_f64();
            let v = if v.is_finite() { v.clamp(lo, hi) } else { lo };
            return Some(format::number(v, places, false));
        }
        if let Some(rest) = strip_op(params, "chance") {
            let percent = parse_num(rest)?;
            return Some(yes_no(self.next_f64() * 100.0 < percent));
        }
        if let Some((a, b)) = params.split_once('_')
            && let (Ok(min), Ok(max)) = (a.trim().parse::<i64>(), b.trim().parse::<i64>())
        {
            return Some(self.range(min, max).to_string());
        }
        if params.contains(',') {
            let items: Vec<&str> = params.split(',').collect();
            return Some(items[(self.next_u64() % items.len() as u64) as usize].to_owned());
        }
        None
    }
}

impl Default for Random {
    fn default() -> Self {
        Self::new()
    }
}

fn splitmix(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Expansion for Random {
    fn identifier(&self) -> &str {
        "random"
    }
    fn author(&self) -> &str {
        super::AUTHOR
    }
    fn version(&self) -> &str {
        super::VERSION
    }
    fn description(&self) -> &str {
        "Random numbers and random choices."
    }
    fn placeholders(&self) -> Vec<String> {
        [
            "%random_<min>_<max>%",
            "%random_<a>,<b>,<c>%",
            "%random_decimal_<min>_<max>[_<decimals>]%",
            "%random_chance_<percent>%",
        ]
        .map(str::to_owned)
        .to_vec()
    }
    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        let owned;
        let params = if params.contains('%') {
            owned = cx.resolve(params);
            owned.as_str()
        } else {
            params
        };
        self.answer(params, |b| cx.bool_text(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Registry;
    use crate::settings::Settings;
    use crate::snapshot::Snapshot;

    fn seeded(seed: u64) -> Registry {
        let r = Registry::new(Settings::default(), Snapshot::new());
        r.register(std::sync::Arc::new(Random::with_seed(seed)), "t")
            .unwrap();
        r
    }

    fn rnd(r: &Registry, p: &str) -> Option<String> {
        r.value("random", p, None)
    }

    #[test]
    fn same_seed_same_sequence() {
        let a = seeded(42);
        let b = seeded(42);
        let c = seeded(43);
        let seq = |r: &Registry| {
            (0..20)
                .map(|_| rnd(r, "1_1000000").unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(seq(&a), seq(&b));
        assert_ne!(seq(&seeded(42)), seq(&c));
    }

    #[test]
    fn integers_stay_in_range_and_cover_it() {
        let r = seeded(1);
        let mut seen = [false; 6];
        for _ in 0..600 {
            let v: i64 = rnd(&r, "1_6").unwrap().parse().unwrap();
            assert!((1..=6).contains(&v));
            seen[(v - 1) as usize] = true;
        }
        assert!(seen.iter().all(|s| *s), "{seen:?}");
        for _ in 0..200 {
            let v: i64 = rnd(&r, "-3_3").unwrap().parse().unwrap();
            assert!((-3..=3).contains(&v));
            let v: i64 = rnd(&r, "5_-5").unwrap().parse().unwrap();
            assert!((-5..=5).contains(&v));
        }
        assert_eq!(rnd(&r, "7_7").as_deref(), Some("7"));
        assert_eq!(rnd(&r, "-9_-9").as_deref(), Some("-9"));
    }

    #[test]
    fn extreme_ranges_do_not_overflow() {
        let r = seeded(2);
        let min = i64::MIN.to_string();
        let max = i64::MAX.to_string();
        for _ in 0..100 {
            assert!(
                rnd(&r, &format!("{min}_{max}"))
                    .unwrap()
                    .parse::<i64>()
                    .is_ok()
            );
            let v: i64 = rnd(&r, &format!("{}_{max}", i64::MAX - 1))
                .unwrap()
                .parse()
                .unwrap();
            assert!(v >= i64::MAX - 1);
            let v: i64 = rnd(&r, &format!("{min}_{}", i64::MIN + 1))
                .unwrap()
                .parse()
                .unwrap();
            assert!(v <= i64::MIN + 1);
        }
    }

    #[test]
    fn rough_uniformity() {
        let g = Random::with_seed(99);
        let mut counts = [0u32; 10];
        for _ in 0..20_000 {
            counts[g.range(0, 9) as usize] += 1;
        }
        for c in counts {
            assert!((1500..2500).contains(&c), "{counts:?}");
        }
        let mean: f64 = (0..10_000).map(|_| g.next_f64()).sum::<f64>() / 10_000.0;
        assert!((0.45..0.55).contains(&mean), "{mean}");
    }

    #[test]
    fn choices() {
        let r = seeded(3);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..200 {
            seen.insert(rnd(&r, "red,green,blue").unwrap());
        }
        assert_eq!(
            seen.into_iter().collect::<Vec<_>>(),
            ["blue", "green", "red"]
        );
        assert!(rnd(&r, "only,").unwrap().len() <= 4);
        assert_eq!(rnd(&r, ",").as_deref(), Some(""));
        let item = rnd(&r, "a_b,a_b").unwrap();
        assert_eq!(item, "a_b");
        let item = rnd(&r, "1,2_3").unwrap();
        assert!(item == "1" || item == "2_3");
        assert_eq!(rnd(&r, "ä,ä").as_deref(), Some("ä"));
    }

    #[test]
    fn decimals() {
        let r = seeded(4);
        for _ in 0..200 {
            let text = rnd(&r, "decimal_1_2").unwrap();
            let v: f64 = text.parse().unwrap();
            assert!((1.0..=2.0).contains(&v), "{text}");
            assert!(
                text.split('.').nth(1).is_none_or(|f| f.len() == 2),
                "{text}"
            );
            let v: f64 = rnd(&r, "decimal_5_-5_0").unwrap().parse().unwrap();
            assert!((-5.0..=5.0).contains(&v));
        }
        assert_eq!(rnd(&r, "decimal_3_3_1").as_deref(), Some("3.0"));
        assert_eq!(rnd(&r, "decimal_0.5_0.5_3").as_deref(), Some("0.500"));
        for bad in [
            "decimal_1",
            "decimal_x_2",
            "decimal_1_2_11",
            "decimal_1_2_x",
            "decimal_1_2_3_4",
            "decimal_",
            "decimal_1e999_2",
        ] {
            assert_eq!(rnd(&r, bad), None, "{bad}");
        }
        assert!(rnd(&r, "decimal_-1e300_1e300").is_some());
    }

    #[test]
    fn chance() {
        let r = seeded(5);
        assert_eq!(rnd(&r, "chance_0").as_deref(), Some("no"));
        assert_eq!(rnd(&r, "chance_100").as_deref(), Some("yes"));
        assert_eq!(rnd(&r, "chance_150").as_deref(), Some("yes"));
        assert_eq!(rnd(&r, "chance_-5").as_deref(), Some("no"));
        let yes = (0..2000)
            .filter(|_| rnd(&r, "chance_25").as_deref() == Some("yes"))
            .count();
        assert!((350..650).contains(&yes), "{yes}");
        assert_eq!(rnd(&r, "chance_x"), None);
        assert_eq!(rnd(&r, "chance_"), None);
    }

    #[test]
    fn malformed_input_is_not_answered() {
        let r = seeded(6);
        for p in [
            "",
            "x",
            "1",
            "1_x",
            "x_1",
            "1_2_3",
            "1.5_2",
            "99999999999999999999_1",
            "_",
            "random",
        ] {
            assert_eq!(rnd(&r, p), None, "{p:?}");
        }
    }

    #[test]
    fn clock_seeded_generators_differ() {
        let a = Random::new();
        let b = Random::new();
        let xs: Vec<u64> = (0..4).map(|_| a.next_u64()).collect();
        let ys: Vec<u64> = (0..4).map(|_| b.next_u64()).collect();
        assert_ne!(xs, ys);
        assert!(xs.iter().all(|x| *x != 0));
    }

    #[test]
    fn zero_seed_works() {
        let g = Random::with_seed(0);
        assert_ne!(g.next_u64(), g.next_u64());
    }

    #[test]
    fn nested_placeholders_resolve() {
        let r = crate::expansions::util::testing::registry();
        let v: i64 = r
            .resolve_text(None, None, "%random_{math_2+3}_{math_2+3}%")
            .parse()
            .unwrap();
        assert_eq!(v, 5);
    }
}
