//! `%math_<expression>%` and `%math_<precision>[:<rounding>]_<expression>%`.
//!
//! A hand-written recursive descent evaluator on `f64`. It never panics, never recurses deeper
//! than [`MAX_DEPTH`] and refuses expressions longer than [`MAX_LEN`] bytes.
//!
//! Grammar (lowest to highest precedence):
//!
//! ```text
//! expr    = term   { ("+" | "-") term }
//! term    = unary  { ("*" | "/" | "%") unary }
//! unary   = { "+" | "-" } power
//! power   = atom [ "^" unary ]            right associative: 2^3^2 = 2^(3^2); -2^2 = -4
//! atom    = number | constant | name "(" [expr {"," expr}] ")" | "(" expr ")"
//! ```

use super::{Rounding, parse_precision_mode, round_to};
use crate::engine::{Context, format};

/// The longest expression in bytes.
pub const MAX_LEN: usize = 512;
/// The deepest nesting of parentheses, function calls and `^` chains.
pub const MAX_DEPTH: usize = 64;

/// What the placeholder answers for text that is not an expression.
pub const INVALID: &str = "Invalid expression";
/// What it answers for a division or remainder by zero.
pub const DIV_ZERO: &str = "Division by zero";

expansion!(
    Math,
    "math",
    "Evaluates arithmetic expressions with functions and constants.",
    [
        "%math_<expression>%",
        "%math_<precision>_<expression>%",
        "%math_<precision>:<rounding>_<expression>%"
    ],
    request
);

/// Why an expression has no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathError {
    /// Not a valid expression (syntax, unknown name, wrong argument count, too long or deep).
    Invalid,
    /// A division or remainder by zero, or `0` to a negative power.
    DivideByZero,
}

fn request(cx: &Context<'_>, params: &str) -> Option<String> {
    if params.trim().is_empty() {
        return None;
    }
    let owned;
    let params = if params.contains('%') {
        owned = cx.resolve(params);
        owned.as_str()
    } else {
        params
    };
    Some(answer(params))
}

/// The placeholder's answer for `params` (options and expression).
pub fn answer(params: &str) -> String {
    let (precision, mode, expression) = split_options(params);
    match evaluate(expression) {
        Ok(v) => render(v, precision, mode),
        Err(MathError::DivideByZero) => DIV_ZERO.to_owned(),
        Err(MathError::Invalid) => INVALID.to_owned(),
    }
}

/// Splits `[<precision>[:<rounding>]_]<expression>`. The option head is taken only when it is
/// all digits (optionally with a rounding mode), so `3_1+1` is precision 3 and `2+2` is a
/// plain expression.
fn split_options(params: &str) -> (Option<usize>, Rounding, &str) {
    if let Some((head, rest)) = params.split_once('_')
        && let Some((p, m)) = parse_precision_mode(head.trim())
    {
        return (p, m.unwrap_or(Rounding::HalfUp), rest);
    }
    (None, Rounding::HalfUp, params)
}

/// Formats a result. Without a precision a whole number prints without decimals and anything
/// else with up to three decimals (trailing zeros removed); with a precision it prints exactly
/// that many decimals. `NaN`, `Infinity` and `-Infinity` print as such.
pub fn render(v: f64, precision: Option<usize>, mode: Rounding) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    match precision {
        Some(p) => format::number(round_to(v, p, mode), p, false),
        None => {
            if v.abs() >= 1e15 {
                return format::number(v, 0, false);
            }
            let r = round_to(v, 3, mode);
            if r.fract() == 0.0 {
                format::number(r, 0, false)
            } else {
                format::trim_zeros(&format::number(r, 3, false))
            }
        }
    }
}

/// Evaluates an expression.
pub fn evaluate(source: &str) -> Result<f64, MathError> {
    if source.len() > MAX_LEN || !source.is_ascii() {
        return Err(MathError::Invalid);
    }
    let mut p = Parser {
        b: source.as_bytes(),
        i: 0,
        depth: 0,
    };
    let v = p.expr()?;
    p.ws();
    if p.i != p.b.len() {
        return Err(MathError::Invalid);
    }
    Ok(v)
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    depth: usize,
}

type Res = Result<f64, MathError>;

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.b.get(self.i).copied()
    }

    fn enter(&mut self) -> Result<(), MathError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            Err(MathError::Invalid)
        } else {
            Ok(())
        }
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    fn expr(&mut self) -> Res {
        let mut v = self.term()?;
        while let Some(op @ (b'+' | b'-')) = self.peek() {
            self.i += 1;
            let r = self.term()?;
            v = if op == b'+' { v + r } else { v - r };
        }
        Ok(v)
    }

    fn term(&mut self) -> Res {
        let mut v = self.unary()?;
        while let Some(op @ (b'*' | b'/' | b'%')) = self.peek() {
            self.i += 1;
            let r = self.unary()?;
            v = match op {
                b'*' => v * r,
                _ if r == 0.0 => return Err(MathError::DivideByZero),
                b'/' => v / r,
                _ => v % r,
            };
        }
        Ok(v)
    }

    fn unary(&mut self) -> Res {
        let mut negative = false;
        while let Some(c @ (b'+' | b'-')) = self.peek() {
            self.i += 1;
            if c == b'-' {
                negative = !negative;
            }
        }
        let v = self.power()?;
        Ok(if negative { -v } else { v })
    }

    fn power(&mut self) -> Res {
        let base = self.atom()?;
        if self.peek() == Some(b'^') {
            self.i += 1;
            self.enter()?;
            let exponent = self.unary();
            self.leave();
            return pow(base, exponent?);
        }
        Ok(base)
    }

    fn atom(&mut self) -> Res {
        match self.peek() {
            Some(b'(') => {
                self.i += 1;
                self.enter()?;
                let v = self.expr();
                self.leave();
                let v = v?;
                if self.peek() != Some(b')') {
                    return Err(MathError::Invalid);
                }
                self.i += 1;
                Ok(v)
            }
            Some(c) if c.is_ascii_digit() || c == b'.' => self.number(),
            Some(c) if c.is_ascii_alphabetic() => self.name(),
            _ => Err(MathError::Invalid),
        }
    }

    fn number(&mut self) -> Res {
        let start = self.i;
        let digits = |p: &mut Self| {
            while p.i < p.b.len() && p.b[p.i].is_ascii_digit() {
                p.i += 1;
            }
        };
        digits(self);
        if self.b.get(self.i) == Some(&b'.') {
            self.i += 1;
            digits(self);
        }
        if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
            let mut j = self.i + 1;
            if matches!(self.b.get(j), Some(b'+' | b'-')) {
                j += 1;
            }
            if self.b.get(j).is_some_and(u8::is_ascii_digit) {
                self.i = j;
                digits(self);
            }
        }
        let text = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| MathError::Invalid)?;
        if text == "." {
            return Err(MathError::Invalid);
        }
        text.parse::<f64>().map_err(|_| MathError::Invalid)
    }

    fn name(&mut self) -> Res {
        let start = self.i;
        while self.i < self.b.len() && self.b[self.i].is_ascii_alphanumeric() {
            self.i += 1;
        }
        let name = std::str::from_utf8(&self.b[start..self.i])
            .map_err(|_| MathError::Invalid)?
            .to_ascii_lowercase();
        if self.peek() != Some(b'(') {
            return match name.as_str() {
                "pi" => Ok(std::f64::consts::PI),
                "e" => Ok(std::f64::consts::E),
                "tau" => Ok(std::f64::consts::TAU),
                "inf" | "infinity" => Ok(f64::INFINITY),
                _ => Err(MathError::Invalid),
            };
        }
        self.i += 1;
        self.enter()?;
        let args = self.args();
        self.leave();
        call(&name, &args?)
    }

    fn args(&mut self) -> Result<Vec<f64>, MathError> {
        let mut args = Vec::new();
        if self.peek() == Some(b')') {
            self.i += 1;
            return Ok(args);
        }
        loop {
            args.push(self.expr()?);
            if args.len() > 16 {
                return Err(MathError::Invalid);
            }
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b')') => {
                    self.i += 1;
                    return Ok(args);
                }
                _ => return Err(MathError::Invalid),
            }
        }
    }
}

fn pow(base: f64, exponent: f64) -> Res {
    if base == 0.0 && exponent < 0.0 {
        return Err(MathError::DivideByZero);
    }
    Ok(base.powf(exponent))
}

fn call(name: &str, a: &[f64]) -> Res {
    let one = |f: fn(f64) -> f64| match a {
        [x] => Ok(f(*x)),
        _ => Err(MathError::Invalid),
    };
    match name {
        "abs" => one(f64::abs),
        "floor" => one(f64::floor),
        "ceil" | "ceiling" => one(f64::ceil),
        "trunc" => one(f64::trunc),
        "sqrt" => one(f64::sqrt),
        "cbrt" => one(f64::cbrt),
        "sin" => one(f64::sin),
        "cos" => one(f64::cos),
        "tan" => one(f64::tan),
        "asin" => one(f64::asin),
        "acos" => one(f64::acos),
        "atan" => one(f64::atan),
        "sinh" => one(f64::sinh),
        "cosh" => one(f64::cosh),
        "tanh" => one(f64::tanh),
        "log" | "log10" => one(f64::log10),
        "log2" => one(f64::log2),
        "ln" => one(f64::ln),
        "exp" => one(f64::exp),
        "radians" | "rad" => one(f64::to_radians),
        "degrees" | "deg" => one(f64::to_degrees),
        "sign" | "signum" => one(|x| {
            if x == 0.0 || x.is_nan() {
                x
            } else {
                x.signum()
            }
        }),
        "round" => match a {
            [x] => Ok(x.round()),
            [x, places] => {
                let places = places.clamp(0.0, 15.0) as usize;
                Ok(round_to(*x, places, Rounding::HalfUp))
            }
            _ => Err(MathError::Invalid),
        },
        "pow" => match a {
            [x, y] => pow(*x, *y),
            _ => Err(MathError::Invalid),
        },
        "atan2" => match a {
            [y, x] => Ok(y.atan2(*x)),
            _ => Err(MathError::Invalid),
        },
        "hypot" => match a {
            [x, y] => Ok(x.hypot(*y)),
            _ => Err(MathError::Invalid),
        },
        "mod" => match a {
            [_, y] if *y == 0.0 => Err(MathError::DivideByZero),
            [x, y] => Ok(x.rem_euclid(*y)),
            _ => Err(MathError::Invalid),
        },
        "min" if !a.is_empty() => Ok(a.iter().copied().fold(f64::INFINITY, f64::min)),
        "max" if !a.is_empty() => Ok(a.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
        "sum" if !a.is_empty() => Ok(a.iter().sum()),
        "avg" | "mean" if !a.is_empty() => Ok(a.iter().sum::<f64>() / a.len() as f64),
        "clamp" => match a {
            [x, lo, hi] if lo <= hi => Ok(x.clamp(*lo, *hi)),
            _ => Err(MathError::Invalid),
        },
        _ => Err(MathError::Invalid),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::expansions::util::testing::get;

    fn m(expr: &str) -> String {
        get("math", expr).unwrap()
    }

    #[test]
    fn precedence_and_associativity() {
        let cases = [
            ("1+2*3", "7"),
            ("(1+2)*3", "9"),
            ("2*3+4", "10"),
            ("10-2-3", "5"),
            ("100/10/2", "5"),
            ("2^3^2", "512"),
            ("(2^3)^2", "64"),
            ("-2^2", "-4"),
            ("(-2)^2", "4"),
            ("2^-1", "0.5"),
            ("2^-2^2", "0.063"),
            ("10%4", "2"),
            ("-10%4", "-2"),
            ("10%-4", "2"),
            ("7%3*2", "2"),
            ("1+2+3+4+5", "15"),
            ("2*3*4", "24"),
            ("8/2*2", "8"),
            ("2+3*4^2", "50"),
            ("3*(2+(4-1))", "15"),
            ("1-(2-3)", "2"),
            ("1-2-3", "-4"),
            ("2^0", "1"),
            ("0^0", "1"),
            ("4^0.5", "2"),
            ("9^(1/2)", "3"),
        ];
        for (e, want) in cases {
            assert_eq!(m(e), want, "{e}");
        }
    }

    #[test]
    fn unary_chains() {
        let cases = [
            ("-5", "-5"),
            ("--5", "5"),
            ("---5", "-5"),
            ("+5", "5"),
            ("+-+-5", "5"),
            ("5--5", "10"),
            ("5+-5", "0"),
            ("5-+5", "0"),
            ("-(-(-3))", "-3"),
            ("-(2+3)", "-5"),
            ("2*-3", "-6"),
            ("2*--3", "6"),
            ("-0", "0"),
            ("-0.0", "0"),
            ("- 5", "-5"),
            ("-pi", "-3.142"),
        ];
        for (e, want) in cases {
            assert_eq!(m(e), want, "{e}");
        }
    }

    #[test]
    fn whitespace_is_ignored() {
        for (e, want) in [
            (" 1 + 2 ", "3"),
            ("1\t+\t2", "3"),
            ("  ( 1 + 2 ) * 3  ", "9"),
            ("max ( 1 , 2 )", "2"),
            ("2 ^ 3", "8"),
        ] {
            assert_eq!(m(e), want, "{e:?}");
        }
    }

    #[test]
    fn numbers() {
        let cases = [
            ("0", "0"),
            ("007", "7"),
            ("1.5", "1.5"),
            (".5", "0.5"),
            ("5.", "5"),
            ("1e3", "1000"),
            ("1E3", "1000"),
            ("1.5e2", "150"),
            ("1e+2", "100"),
            ("1e-2", "0.01"),
            ("2e3+1", "2001"),
            ("1/3", "0.333"),
            ("2/3", "0.667"),
            ("0.0004", "0"),
            ("0.0005", "0.001"),
            ("1000000*1000000", "1000000000000"),
            ("0.1+0.2", "0.3"),
            ("1/8", "0.125"),
            ("123456789.123456", "123456789.123"),
            ("-0.0004", "0"),
        ];
        for (e, want) in cases {
            assert_eq!(m(e), want, "{e}");
        }
    }

    #[test]
    fn huge_numbers_and_overflow() {
        assert_eq!(m("1e308"), format::number(1e308, 0, false));
        assert_eq!(m("1e308*10"), "Infinity");
        assert_eq!(m("-1e308*10"), "-Infinity");
        assert_eq!(m("1e999"), "Infinity");
        assert_eq!(m("1e308+1e308"), "Infinity");
        assert_eq!(m("1e308*10-1e308*10"), "NaN");
        assert_eq!(m("2^1024"), "Infinity");
        assert_eq!(m("2^10000"), "Infinity");
        assert_eq!(m("exp(1000)"), "Infinity");
        assert_eq!(m("inf-inf"), "NaN");
        assert_eq!(m("9007199254740993"), "9007199254740992");
        assert_eq!(m("1e15"), "1000000000000000");
        assert_eq!(m("1e-320"), "0");
        assert_eq!(m("1e-400"), "0");
        assert_eq!(m("999999999999999999999"), "1000000000000000000000");
    }

    #[test]
    fn division_by_zero_and_nan() {
        for e in [
            "1/0",
            "0/0",
            "5%0",
            "1/(1-1)",
            "0^-1",
            "pow(0,-2)",
            "mod(5,0)",
        ] {
            assert_eq!(m(e), DIV_ZERO, "{e}");
        }
        for e in [
            "sqrt(-1)", "ln(-1)", "log(-5)", "asin(2)", "acos(2)", "(-8)^0.5",
        ] {
            assert_eq!(m(e), "NaN", "{e}");
        }
        assert_eq!(m("ln(0)"), "-Infinity");
        assert_eq!(m("0/5"), "0");
    }

    #[test]
    fn functions_and_constants() {
        let cases = [
            ("abs(-3)", "3"),
            ("round(2.5)", "3"),
            ("round(-2.5)", "-3"),
            ("round(3.14159, 2)", "3.14"),
            ("floor(2.9)", "2"),
            ("floor(-2.1)", "-3"),
            ("ceil(2.1)", "3"),
            ("ceiling(-2.9)", "-2"),
            ("trunc(-2.9)", "-2"),
            ("sqrt(16)", "4"),
            ("sqrt(2)", "1.414"),
            ("cbrt(27)", "3"),
            ("min(3,1,2)", "1"),
            ("max(3,1,2)", "3"),
            ("min(5)", "5"),
            ("pow(2,10)", "1024"),
            ("sin(0)", "0"),
            ("cos(0)", "1"),
            ("tan(0)", "0"),
            ("sin(pi/2)", "1"),
            ("cos(pi)", "-1"),
            ("sin(radians(90))", "1"),
            ("degrees(pi)", "180"),
            ("atan2(1,1)*4", "3.142"),
            ("log(1000)", "3"),
            ("log10(100)", "2"),
            ("log2(8)", "3"),
            ("ln(e)", "1"),
            ("exp(0)", "1"),
            ("pi", "3.142"),
            ("e", "2.718"),
            ("tau", "6.283"),
            ("PI", "3.142"),
            ("ABS(-1)", "1"),
            ("sign(-9)", "-1"),
            ("sign(0)", "0"),
            ("sign(4)", "1"),
            ("hypot(3,4)", "5"),
            ("mod(-1,5)", "4"),
            ("sum(1,2,3)", "6"),
            ("avg(1,2,3,4)", "2.5"),
            ("clamp(15,0,10)", "10"),
            ("clamp(-5,0,10)", "0"),
            ("max(1, abs(-5), min(7, 9))", "7"),
            ("sqrt(abs(-16))+1", "5"),
            ("abs(min(-1,-2))", "2"),
            ("2*pi", "6.283"),
            ("sinh(0)", "0"),
            ("cosh(0)", "1"),
            ("tanh(0)", "0"),
        ];
        for (e, want) in cases {
            assert_eq!(m(e), want, "{e}");
        }
    }

    #[test]
    fn invalid_expressions() {
        for e in [
            "1+",
            "+",
            "*",
            "1*",
            "(1",
            "1)",
            "()",
            "(",
            ")",
            "1 2",
            "1..2",
            ".",
            "..",
            "1e",
            "abc",
            "foo(1)",
            "abs()",
            "abs(1,2)",
            "pow(1)",
            "min()",
            "1+*2",
            "1**2",
            "2(3)",
            "pi pi",
            "sqrt",
            "sin(",
            "sin(1",
            "max(1,)",
            "max(,1)",
            "1,2",
            "round(1,2,3)",
            "clamp(1,5,0)",
            "1+ +",
            "#",
            "1 = 1",
            "1;2",
            "ä",
            "5!",
            "x",
            "1e5e5",
            "0x10",
            "atan2(1)",
            "hypot(1)",
            "mod(1)",
            "sqrt(1,2)",
            "$",
            "\"1\"",
            "[1]",
            "{1}",
        ] {
            assert_eq!(m(e), INVALID, "{e:?}");
        }
    }

    #[test]
    fn empty_params_are_not_answered() {
        assert_eq!(get("math", ""), None);
        assert_eq!(get("math", "   "), None);
    }

    #[test]
    fn limits() {
        let long = "1+".repeat(300) + "1";
        assert_eq!(m(&long), INVALID);
        let exact = "1+".repeat(255) + "1"; // 511 bytes
        assert_eq!(m(&exact), "256");
        // 64 nested parentheses are fine, 65 are not.
        let ok = format!("{}1{}", "(".repeat(64), ")".repeat(64));
        assert_eq!(m(&ok), "1");
        let deep = format!("{}1{}", "(".repeat(65), ")".repeat(65));
        assert_eq!(m(&deep), INVALID);
    }

    #[test]
    fn thousand_deep_nesting_does_not_overflow_the_stack() {
        for n in [100, 255] {
            let s = format!("{}1{}", "(".repeat(n), ")".repeat(n));
            assert_eq!(answer(&s), INVALID);
        }
        // Past the length limit as well: evaluate directly, bypassing nothing.
        let s = format!("{}1{}", "(".repeat(1000), ")".repeat(1000));
        assert_eq!(evaluate(&s), Err(MathError::Invalid));
        let s = "-".repeat(10_000) + "1";
        assert_eq!(evaluate(&s), Err(MathError::Invalid));
        let s = "abs(".repeat(1000) + "1" + &")".repeat(1000);
        assert_eq!(evaluate(&s), Err(MathError::Invalid));
        let s = "1^".repeat(1000) + "1";
        assert_eq!(evaluate(&s), Err(MathError::Invalid));
        // Within the length limit: deep power chains and function nesting.
        let s = "1^".repeat(200) + "1";
        assert_eq!(evaluate(&s), Err(MathError::Invalid));
        let s = "abs(".repeat(100) + "1" + &")".repeat(100);
        assert_eq!(evaluate(&s), Err(MathError::Invalid));
        let s = "abs(".repeat(60) + "-1" + &")".repeat(60);
        assert_eq!(m(&s), "1");
    }

    #[test]
    fn long_unary_and_flat_chains_are_fine() {
        let s = "-".repeat(400) + "1";
        assert_eq!(m(&s), "1");
        let s = "-".repeat(401) + "1";
        assert_eq!(m(&s), "-1");
        let s = "2*".repeat(200) + "1";
        assert!(m(&s).starts_with("1"));
    }

    #[test]
    fn precision_and_rounding_options() {
        let cases = [
            ("0_1/3", "0"),
            ("2_1/3", "0.33"),
            ("5_1/3", "0.33333"),
            ("2_5", "5.00"),
            ("0_2.5", "3"),
            ("2_2.675", "2.68"),
            ("2:halfup_2.675", "2.68"),
            ("2:halfdown_2.675", "2.67"),
            ("0:halfeven_2.5", "2"),
            ("0:halfeven_3.5", "4"),
            ("0:up_2.1", "3"),
            ("0:down_2.9", "2"),
            ("0:ceiling_-2.9", "-2"),
            ("0:floor_-2.1", "-3"),
            ("1:floor_9.99", "9.9"),
            ("3_1000000/7", "142857.143"),
            ("1_-0.04", "0.0"),
            ("0_-0.4", "0"),
            (":floor_2.9", "2.9"),
            ("15_1/3", "0.333333333333333"),
            ("99_1/4", "0.250000000000000"),
            ("2_ 7 ", "7.00"),
            ("1_1e20", "100000000000000000000.0"),
        ];
        for (e, want) in cases {
            assert_eq!(m(e), want, "{e}");
        }
        // Errors keep their text with options.
        assert_eq!(m("2_1/0"), DIV_ZERO);
        assert_eq!(m("2_1+"), INVALID);
        assert_eq!(m("2_sqrt(-1)"), "NaN");
        assert_eq!(m("2_1e999"), "Infinity");
    }

    #[test]
    fn option_head_is_only_taken_when_it_is_digits() {
        // Not an option head: the whole text is the expression, `_` is invalid in it.
        assert_eq!(m("abc_1"), INVALID);
        assert_eq!(m("2:bogus_1"), INVALID);
        assert_eq!(m("123_1"), INVALID);
        // Digits with a rest: precision.
        assert_eq!(m("1_1"), "1.0");
    }

    #[test]
    fn nested_placeholders_that_remain_are_resolved() {
        use crate::engine::Registry;
        use crate::settings::Settings;
        use crate::snapshot::Snapshot;
        let r = Registry::new(Settings::default(), Snapshot::new());
        for e in crate::expansions::util::all(&Settings::default(), &Snapshot::new()) {
            r.register(e, "t").unwrap();
        }
        assert_eq!(r.resolve_text(None, None, "%math_{math_2+3}*2%"), "10");
        // A literal percent sign in params that came through is resolved by the math expansion.
        assert_eq!(r.value("math", "%math_1+1%+1", None).as_deref(), Some("3"));
        assert_eq!(
            r.resolve_text(None, None, "%math_1+%"),
            "Invalid expression"
        );
    }

    #[test]
    fn garbage_never_panics() {
        // A small deterministic generator over a hostile alphabet.
        let alphabet: Vec<&str> = vec![
            "(", ")", "+", "-", "*", "/", "%", "^", ".", ",", " ", "0", "1", "9", "e", "E", "pi",
            "abs", "sqrt", "min", "max", "round", "x", "_", ":", "inf", "nan", "1e308", "1e999",
            "ä", "\u{0}", "\n", "0.0", "00", "--", "^^", "()", "((", "))",
        ];
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..4000 {
            let n = (next() % 24) as usize;
            let mut s = String::new();
            for _ in 0..n {
                s.push_str(alphabet[(next() % alphabet.len() as u64) as usize]);
            }
            let out = answer(&s);
            assert!(!out.is_empty(), "{s:?}");
            let _ = evaluate(&s);
        }
        // Random bytes through the whole expansion.
        for _ in 0..500 {
            let n = (next() % 64) as usize;
            let s: String = (0..n)
                .map(|_| char::from_u32((next() % 0x2FF) as u32).unwrap_or('?'))
                .collect();
            let _ = answer(&s);
        }
    }

    #[test]
    fn valid_random_expressions_match_a_reference() {
        // Left-to-right expressions of + and * with small ints against a reference evaluator.
        let mut state: u64 = 12345;
        let mut next = move || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as i64
        };
        for _ in 0..500 {
            let n = 1 + (next() % 6) as usize;
            let nums: Vec<i64> = (0..=n).map(|_| next() % 20).collect();
            let ops: Vec<char> = (0..n)
                .map(|_| if next() % 2 == 0 { '+' } else { '*' })
                .collect();
            let mut text = nums[0].to_string();
            for (op, num) in ops.iter().zip(&nums[1..]) {
                text.push(*op);
                text.push_str(&num.to_string());
            }
            // Reference: sum of products.
            let mut total = 0i64;
            let mut product = nums[0];
            for (op, num) in ops.iter().zip(&nums[1..]) {
                if *op == '*' {
                    product *= num;
                } else {
                    total += product;
                    product = *num;
                }
            }
            total += product;
            assert_eq!(m(&text), total.to_string(), "{text}");
        }
    }

    #[test]
    fn render_edge_cases() {
        assert_eq!(render(f64::NAN, Some(2), Rounding::Up), "NaN");
        assert_eq!(render(f64::INFINITY, None, Rounding::Up), "Infinity");
        assert_eq!(render(f64::NEG_INFINITY, None, Rounding::Up), "-Infinity");
        assert_eq!(render(-0.0, None, Rounding::HalfUp), "0");
        assert_eq!(render(-0.0, Some(2), Rounding::HalfUp), "0.00");
        assert_eq!(render(1234.5, None, Rounding::HalfUp), "1234.5");
    }
}
