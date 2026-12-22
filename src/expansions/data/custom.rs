//! The `custom` expansion: placeholders written in `config.toml`.
//!
//! `[[custom.placeholder]]` entries become `%custom_<id>%`. One expansion answers all of them
//! (PlaceholderAPI's Javascript expansion does the same with `%javascript_<id>%`). It does not
//! [`persist`](crate::engine::Expansion::persist): a reload builds it again from the new
//! config.
//!
//! Every entry is checked once, at load: ids, counts, lengths, key names, conditions. A bad
//! entry is skipped with a message, the others stay. Texts may hold nested placeholders; they
//! are resolved when asked (one level deeper), so a placeholder that refers to itself ends at
//! the engine's depth limit and leaves the inner token as written.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::engine::{Context, Expansion, format};
use crate::settings::{CustomDef, Settings};

use super::animation::{self, Playback};

/// Most entries read from the config; the rest are ignored with a message.
pub const MAX_DEFINITIONS: usize = 512;
/// Longest text (a value, a frame, a template, a condition) in characters.
pub const MAX_TEXT_CHARS: usize = 4096;
/// Most values, frames, cases or rules in one entry.
pub const MAX_ENTRIES: usize = 256;
/// Most comparisons in one `all` or `any` rule.
pub const MAX_CONDITIONS: usize = 16;
/// Longest id in bytes.
pub const MAX_ID_LEN: usize = 48;

/// Whether `id` is a legal name: 1 to [`MAX_ID_LEN`] of `a-z 0-9 . -`. No `_`: it separates
/// the id from its argument (`%custom_<id>_<n>%`).
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-'))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Eq,
    Ne,
    Ge,
    Le,
    Gt,
    Lt,
    Contains,
    StartsWith,
    EndsWith,
}

const OPERATORS: [(&str, Op); 9] = [
    (" == ", Op::Eq),
    (" != ", Op::Ne),
    (" >= ", Op::Ge),
    (" <= ", Op::Le),
    (" > ", Op::Gt),
    (" < ", Op::Lt),
    (" contains ", Op::Contains),
    (" startswith ", Op::StartsWith),
    (" endswith ", Op::EndsWith),
];

/// One comparison such as `{player_level} >= 10`, or a lone value that must read as true.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Comparison {
    negate: bool,
    left: String,
    /// `None`: the left side alone is a boolean.
    test: Option<(Op, String)>,
}

impl Comparison {
    fn parse(text: &str) -> Result<Self, String> {
        check_text(text, "condition")?;
        let mut body = text.trim_start();
        let negate = body.starts_with('!');
        if negate {
            body = &body[1..];
        }
        if body.trim().is_empty() {
            return Err("empty condition".into());
        }
        let lower = body.to_ascii_lowercase();
        let found = find_operator(&lower, true).or_else(|| find_operator(&lower, false));
        match found {
            Some((at, len, op)) => Ok(Self {
                negate,
                left: body[..at].to_owned(),
                test: Some((op, body[at + len..].to_owned())),
            }),
            None => {
                let words: Vec<&str> = body.split_whitespace().collect();
                if words.len() == 3 && words[1].chars().all(|c| "=!<>~".contains(c)) {
                    return Err(format!(
                        "unknown operator \"{}\" in \"{}\" (use == != > >= < <= contains \
                         startswith endswith)",
                        words[1],
                        text.trim()
                    ));
                }
                Ok(Self {
                    negate,
                    left: body.to_owned(),
                    test: None,
                })
            }
        }
    }

    fn eval(&self, cx: &Context<'_>) -> bool {
        let result = match &self.test {
            None => format::parse_bool(&side(cx, &self.left)).unwrap_or(false),
            Some((op, right)) => compare(*op, &side(cx, &self.left), &side(cx, right)),
        };
        result != self.negate
    }
}

/// The first operator in `lower` (ASCII lower-cased text). With `skip_quoted` an operator inside
/// `"quotes"` is text, so `"a == b" == c` compares the quoted text with `c`.
fn find_operator(lower: &str, skip_quoted: bool) -> Option<(usize, usize, Op)> {
    let mut quoted = false;
    for (at, byte) in lower.bytes().enumerate() {
        if skip_quoted && byte == b'"' {
            quoted = !quoted;
        }
        if quoted || !matches!(byte, b' ') {
            continue;
        }
        for (pattern, op) in OPERATORS {
            if lower[at..].starts_with(pattern) {
                return Some((at, pattern.len(), op));
            }
        }
    }
    None
}

/// One side of a comparison: resolved, and trimmed unless it was written in `"quotes"`.
fn side(cx: &Context<'_>, raw: &str) -> String {
    let raw = raw.trim();
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        cx.resolve(&raw[1..raw.len() - 1])
    } else {
        cx.resolve(raw).trim().to_owned()
    }
}

/// A finite number, or `None`.
fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|n| n.is_finite())
}

fn compare(op: Op, left: &str, right: &str) -> bool {
    match op {
        Op::Contains => return left.contains(right),
        Op::StartsWith => return left.starts_with(right),
        Op::EndsWith => return left.ends_with(right),
        _ => {}
    }
    if let (Some(a), Some(b)) = (number(left), number(right)) {
        return match op {
            Op::Eq => a == b,
            Op::Ne => a != b,
            Op::Ge => a >= b,
            Op::Le => a <= b,
            Op::Gt => a > b,
            Op::Lt => a < b,
            _ => false,
        };
    }
    match op {
        Op::Eq => left == right,
        Op::Ne => left != right,
        _ => false,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Condition {
    One(Comparison),
    All(Vec<Comparison>),
    Any(Vec<Comparison>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    condition: Condition,
    then: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ListMode {
    Cycle,
    Random,
    Index,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    Static(String),
    Format(String),
    List {
        values: Vec<String>,
        mode: ListMode,
        interval_ms: u64,
        /// For `index` mode: text that resolves to the 1-based position of `%custom_<id>%`.
        index: String,
    },
    Animation {
        frames: Vec<String>,
        interval_ms: u64,
        playback: Playback,
    },
    Conditional {
        rules: Vec<Rule>,
        otherwise: Option<String>,
    },
    Map {
        input: Option<String>,
        cases: Vec<(String, String)>,
        default: Option<String>,
        ignore_case: bool,
    },
}

/// One validated placeholder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    id: String,
    /// Turn `&` codes in the answer into colours.
    colors: bool,
    kind: Kind,
}

impl Definition {
    /// The name inside the namespace.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The kind as written in the config.
    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            Kind::Static(_) => "static",
            Kind::Format(_) => "format",
            Kind::List { .. } => "list",
            Kind::Animation { .. } => "animation",
            Kind::Conditional { .. } => "conditional",
            Kind::Map { .. } => "map",
        }
    }

    fn placeholders(&self) -> Vec<String> {
        let base = format!("%custom_{}%", self.id);
        match &self.kind {
            Kind::List { .. } | Kind::Animation { .. } => vec![
                base,
                format!("%custom_{}_<n>%", self.id),
                format!("%custom_{}_count%", self.id),
            ],
            Kind::Map { input: None, .. } => vec![format!("%custom_{}_<input>%", self.id)],
            _ => vec![base],
        }
    }

    fn answer(&self, cx: &Context<'_>, arg: &str) -> Option<String> {
        let out = match &self.kind {
            Kind::Static(text) | Kind::Format(text) => arg.is_empty().then(|| cx.resolve(text))?,
            Kind::List {
                values,
                mode,
                interval_ms,
                index,
            } => {
                let pick = |i: usize| values.get(i).map(|v| cx.resolve(v));
                match arg {
                    "" => match mode {
                        ListMode::Cycle => pick(animation::frame_index(
                            cx.now_ms(),
                            *interval_ms,
                            values.len(),
                            Playback::Loop,
                        ))?,
                        ListMode::Random => pick(random_below(values.len()))?,
                        ListMode::Index => nth(values, number(&cx.resolve(index))?, cx)?,
                    },
                    "count" | "size" => values.len().to_string(),
                    "random" => pick(random_below(values.len()))?,
                    n => nth(values, number(n)?, cx)?,
                }
            }
            Kind::Animation {
                frames,
                interval_ms,
                playback,
            } => {
                let current =
                    animation::frame_index(cx.now_ms(), *interval_ms, frames.len(), *playback);
                match arg {
                    "" => cx.resolve(frames.get(current)?),
                    "count" | "size" => frames.len().to_string(),
                    "frame" => (current + 1).to_string(),
                    n => nth(frames, number(n)?, cx)?,
                }
            }
            Kind::Conditional { rules, otherwise } => {
                if !arg.is_empty() {
                    return None;
                }
                let hit = rules.iter().find(|rule| match &rule.condition {
                    Condition::One(c) => c.eval(cx),
                    Condition::All(list) => list.iter().all(|c| c.eval(cx)),
                    Condition::Any(list) => list.iter().any(|c| c.eval(cx)),
                });
                match (hit, otherwise) {
                    (Some(rule), _) => cx.resolve(&rule.then),
                    (None, Some(text)) => cx.resolve(text),
                    (None, None) => String::new(),
                }
            }
            Kind::Map {
                input,
                cases,
                default,
                ignore_case,
            } => {
                let value = match input {
                    Some(_) if !arg.is_empty() => return None,
                    Some(text) => cx.resolve(text),
                    None => arg.to_owned(),
                };
                let value = value.trim();
                let hit = cases.iter().find(|(key, _)| {
                    if *ignore_case {
                        key.to_lowercase() == value.to_lowercase()
                    } else {
                        key == value
                    }
                });
                match (hit, default) {
                    (Some((_, text)), _) | (None, Some(text)) => cx.resolve(text),
                    (None, None) => String::new(),
                }
            }
        };
        Some(if self.colors {
            format::colorize(&out)
        } else {
            out
        })
    }
}

/// The 1-based entry `at` of `list`, resolved; an out-of-range position is an empty answer and
/// a fraction is no answer.
fn nth(list: &[String], at: f64, cx: &Context<'_>) -> Option<String> {
    if at.fract() != 0.0 {
        return None;
    }
    let found = if (1.0..=list.len() as f64).contains(&at) {
        list.get(at as usize - 1)
    } else {
        None
    };
    Some(found.map(|v| cx.resolve(v)).unwrap_or_default())
}

/// How many custom placeholders one top-level placeholder may evaluate in total. The depth
/// limit alone does not bound the work: entries that repeat each other 100 times are 100^depth
/// evaluations. When the budget is spent the remaining tokens stay as written.
const WORK_BUDGET: u32 = 2000;

thread_local! {
    static BUDGET: std::cell::Cell<u32> = const { std::cell::Cell::new(WORK_BUDGET) };
}

/// Takes one evaluation from the budget of the running top-level placeholder.
fn spend(depth: usize) -> bool {
    BUDGET.with(|b| {
        if depth == 0 {
            b.set(WORK_BUDGET);
        }
        let left = b.get();
        b.set(left.saturating_sub(1));
        left > 0
    })
}

static COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

/// A pseudo-random number below `n` (`n` 0 gives 0). Not for secrets.
fn random_below(n: usize) -> usize {
    if n <= 1 {
        return 0;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let mut z = nanos ^ COUNTER.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z % n as u64) as usize
}

// ---- Reading the config ----

fn check_text(text: &str, what: &str) -> Result<(), String> {
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(format!("{what} is longer than {MAX_TEXT_CHARS} characters"));
    }
    Ok(())
}

/// Text from a TOML scalar (numbers and booleans are written out).
fn text_of(value: &toml::Value, what: &str) -> Result<String, String> {
    let text = match value {
        toml::Value::String(s) => s.clone(),
        toml::Value::Integer(i) => i.to_string(),
        toml::Value::Float(f) => f.to_string(),
        toml::Value::Boolean(b) => b.to_string(),
        _ => return Err(format!("{what} must be text")),
    };
    check_text(&text, what)?;
    Ok(text)
}

fn required<'a>(table: &'a toml::Table, key: &str) -> Result<&'a toml::Value, String> {
    table
        .get(key)
        .ok_or_else(|| format!("\"{key}\" is missing"))
}

fn optional_text(table: &toml::Table, key: &str) -> Result<Option<String>, String> {
    table
        .get(key)
        .map(|v| text_of(v, &format!("\"{key}\"")))
        .transpose()
}

fn text_list(value: &toml::Value, what: &str) -> Result<Vec<String>, String> {
    let items = value
        .as_array()
        .ok_or_else(|| format!("{what} must be a list"))?;
    if items.is_empty() {
        return Err(format!("{what} is empty"));
    }
    if items.len() > MAX_ENTRIES {
        return Err(format!("{what} has more than {MAX_ENTRIES} entries"));
    }
    items.iter().map(|v| text_of(v, what)).collect()
}

fn bool_of(table: &toml::Table, key: &str) -> Result<Option<bool>, String> {
    table
        .get(key)
        .map(|v| {
            v.as_bool()
                .ok_or_else(|| format!("\"{key}\" must be true or false"))
        })
        .transpose()
}

fn check_keys(table: &toml::Table, allowed: &[&str], warnings: &mut Vec<String>, id: &str) {
    for key in table.keys() {
        if !allowed.contains(&key.as_str()) && !matches!(key.as_str(), "colors" | "description") {
            warnings.push(format!(
                "\"{id}\": unknown key \"{key}\" ignored (this type does not use it)"
            ));
        }
    }
}

fn parse_rule(value: &toml::Value) -> Result<Rule, String> {
    let table = value.as_table().ok_or("a rule must be a table")?;
    for key in table.keys() {
        if !matches!(key.as_str(), "if" | "all" | "any" | "then") {
            return Err(format!("unknown key \"{key}\" in a rule"));
        }
    }
    let then = text_of(required(table, "then")?, "\"then\"")?;
    let forms = ["if", "all", "any"]
        .iter()
        .filter(|k| table.contains_key(**k))
        .count();
    if forms != 1 {
        return Err("a rule needs exactly one of \"if\", \"all\", \"any\"".into());
    }
    let list = |key: &str| -> Result<Vec<Comparison>, String> {
        let texts = text_list(&table[key], &format!("\"{key}\""))?;
        if texts.len() > MAX_CONDITIONS {
            return Err(format!(
                "\"{key}\" has more than {MAX_CONDITIONS} conditions"
            ));
        }
        texts.iter().map(|t| Comparison::parse(t)).collect()
    };
    let condition = if let Some(v) = table.get("if") {
        Condition::One(Comparison::parse(&text_of(v, "\"if\"")?)?)
    } else if table.contains_key("all") {
        Condition::All(list("all")?)
    } else {
        Condition::Any(list("any")?)
    };
    Ok(Rule { condition, then })
}

fn parse_kind(def: &CustomDef, warnings: &mut Vec<String>) -> Result<Kind, String> {
    let t = &def.rest;
    let id = def.id.as_str();
    match def.kind.as_str() {
        "static" => {
            check_keys(t, &["value"], warnings, id);
            Ok(Kind::Static(text_of(required(t, "value")?, "\"value\"")?))
        }
        "format" => {
            check_keys(t, &["template", "value"], warnings, id);
            let v = t
                .get("template")
                .or_else(|| t.get("value"))
                .ok_or("\"template\" is missing")?;
            Ok(Kind::Format(text_of(v, "\"template\"")?))
        }
        "list" => {
            check_keys(
                t,
                &["values", "mode", "interval_ms", "interval_ticks", "index"],
                warnings,
                id,
            );
            let values = text_list(required(t, "values")?, "\"values\"")?;
            let mode = match optional_text(t, "mode")? {
                None => ListMode::Cycle,
                Some(m) => match m.trim().to_ascii_lowercase().as_str() {
                    "cycle" => ListMode::Cycle,
                    "random" => ListMode::Random,
                    "index" => ListMode::Index,
                    other => {
                        return Err(format!(
                            "unknown mode \"{other}\" (use cycle, random or index)"
                        ));
                    }
                },
            };
            Ok(Kind::List {
                values,
                mode,
                interval_ms: animation::parse_interval(t)?,
                index: optional_text(t, "index")?.unwrap_or_else(|| "1".to_owned()),
            })
        }
        "animation" => {
            check_keys(
                t,
                &["frames", "mode", "interval_ms", "interval_ticks"],
                warnings,
                id,
            );
            let playback = match optional_text(t, "mode")? {
                None => Playback::Loop,
                Some(m) => Playback::parse(&m)
                    .ok_or_else(|| format!("unknown mode \"{m}\" (use loop or pingpong)"))?,
            };
            Ok(Kind::Animation {
                frames: text_list(required(t, "frames")?, "\"frames\"")?,
                interval_ms: animation::parse_interval(t)?,
                playback,
            })
        }
        "conditional" => {
            check_keys(t, &["rules", "else", "default"], warnings, id);
            let rules = required(t, "rules")?
                .as_array()
                .ok_or("\"rules\" must be a list of tables")?;
            if rules.is_empty() {
                return Err("\"rules\" is empty".into());
            }
            if rules.len() > MAX_ENTRIES {
                return Err(format!("\"rules\" has more than {MAX_ENTRIES} entries"));
            }
            let rules = rules
                .iter()
                .enumerate()
                .map(|(i, r)| parse_rule(r).map_err(|e| format!("rule #{}: {e}", i + 1)))
                .collect::<Result<Vec<_>, _>>()?;
            let otherwise = match optional_text(t, "else")? {
                Some(text) => Some(text),
                None => optional_text(t, "default")?,
            };
            Ok(Kind::Conditional { rules, otherwise })
        }
        "map" => {
            check_keys(
                t,
                &["input", "cases", "map", "default", "ignore_case"],
                warnings,
                id,
            );
            let table = t
                .get("cases")
                .or_else(|| t.get("map"))
                .ok_or("\"cases\" is missing")?
                .as_table()
                .ok_or("\"cases\" must be a table")?;
            if table.is_empty() {
                return Err("\"cases\" is empty".into());
            }
            if table.len() > MAX_ENTRIES {
                return Err(format!("\"cases\" has more than {MAX_ENTRIES} entries"));
            }
            let ignore_case = bool_of(t, "ignore_case")?.unwrap_or(true);
            let mut cases = Vec::new();
            let mut seen = BTreeSet::new();
            for (key, value) in table {
                check_text(key, "a case key")?;
                let folded = if ignore_case {
                    key.to_lowercase()
                } else {
                    key.clone()
                };
                if seen.insert(folded) {
                    cases.push((key.clone(), text_of(value, "a case value")?));
                } else {
                    warnings.push(format!("\"{id}\": case \"{key}\" repeats an earlier one"));
                }
            }
            Ok(Kind::Map {
                input: optional_text(t, "input")?,
                cases,
                default: optional_text(t, "default")?,
                ignore_case,
            })
        }
        other => Err(format!(
            "unknown type \"{other}\" (use static, format, list, animation, conditional or map)"
        )),
    }
}

fn parse_one(def: &CustomDef, warnings: &mut Vec<String>) -> Result<Definition, String> {
    let id = def.id.trim().to_ascii_lowercase();
    if !valid_id(&id) {
        return Err(format!(
            "invalid id (use 1 to {MAX_ID_LEN} of a-z, 0-9, '.', '-')"
        ));
    }
    let def = CustomDef {
        id: id.clone(),
        ..def.clone()
    };
    let kind = parse_kind(&def, warnings)?;
    if let Kind::Static(text) | Kind::Format(text) = &kind
        && text.contains(&format!("custom_{id}"))
    {
        warnings.push(format!(
            "\"{id}\": the text refers to itself; it will stop at the depth limit"
        ));
    }
    let colors = bool_of(&def.rest, "colors")?.unwrap_or(matches!(kind, Kind::Format(_)));
    Ok(Definition { id, colors, kind })
}

/// Validates the config entries: the usable placeholders and a message per problem. At most
/// [`MAX_DEFINITIONS`] are used; an id that appears twice keeps its first entry.
pub fn parse_definitions(defs: &[CustomDef]) -> (Vec<Definition>, Vec<String>) {
    let mut out: Vec<Definition> = Vec::new();
    let mut warnings = Vec::new();
    for (index, def) in defs.iter().enumerate() {
        if out.len() >= MAX_DEFINITIONS {
            warnings.push(format!(
                "more than {MAX_DEFINITIONS} placeholders: the rest are ignored"
            ));
            break;
        }
        let name = if def.id.is_empty() {
            format!("#{}", index + 1)
        } else {
            format!("\"{}\"", def.id)
        };
        let mut local = Vec::new();
        match parse_one(def, &mut local) {
            Ok(parsed) => {
                if out.iter().any(|d| d.id == parsed.id) {
                    warnings.push(format!("{name}: duplicate id, the first one is used"));
                } else {
                    out.push(parsed);
                }
            }
            Err(error) => warnings.push(format!("{name}: {error}; entry skipped")),
        }
        warnings.extend(local);
    }
    (out, warnings)
}

/// The `custom` expansion.
#[derive(Debug, Default)]
pub struct Custom {
    defs: BTreeMap<String, Definition>,
}

impl Custom {
    /// Builds it from validated definitions.
    pub fn new(defs: Vec<Definition>) -> Self {
        Self {
            defs: defs.into_iter().map(|d| (d.id.clone(), d)).collect(),
        }
    }

    /// Builds it from the settings, with the messages about bad entries.
    pub fn from_settings(settings: &Settings) -> (Self, Vec<String>) {
        let (defs, warnings) = parse_definitions(&settings.custom);
        (Self::new(defs), warnings)
    }

    /// How many placeholders it answers.
    pub fn len(&self) -> usize {
        self.defs.len()
    }

    /// Whether it answers none.
    pub fn is_empty(&self) -> bool {
        self.defs.is_empty()
    }
}

impl Expansion for Custom {
    fn identifier(&self) -> &str {
        "custom"
    }

    fn author(&self) -> &str {
        super::AUTHOR
    }

    fn version(&self) -> &str {
        super::VERSION
    }

    fn description(&self) -> &str {
        "Placeholders defined in the config: static, format, list, animation, conditional, map"
    }

    fn persist(&self) -> bool {
        false
    }

    fn placeholders(&self) -> Vec<String> {
        self.defs
            .values()
            .flat_map(Definition::placeholders)
            .collect()
    }

    fn request(&self, cx: &Context<'_>, params: &str) -> Option<String> {
        if !spend(cx.depth) {
            return None;
        }
        let (id, arg) = params.split_once('_').unwrap_or((params, ""));
        self.defs.get(&id.to_ascii_lowercase())?.answer(cx, arg)
    }
}

#[cfg(test)]
mod tests {
    use super::super::testutil::{registry, settings, uuid};
    use super::*;

    fn defs(toml_text: &str) -> (Vec<Definition>, Vec<String>) {
        parse_definitions(&settings(toml_text).custom)
    }

    /// Resolves for Steve (ping 40, "level" 4).
    fn resolve(config: &str, text: &str) -> String {
        registry(config).resolve_all(Some(uuid(1)), None, text)
    }

    #[test]
    fn static_value_with_nested_placeholders_and_escapes() {
        let c = r#"
            [[custom.placeholder]]
            id = "hello"
            value = "Hi {player_name}, ping %player_ping%\\%"
        "#;
        assert_eq!(resolve(c, "%custom_hello%"), "Hi Steve, ping 40%");
        assert_eq!(resolve(c, "%custom_HELLO%"), "Hi Steve, ping 40%");
        assert_eq!(resolve(c, "%custom_hello_x%"), "%custom_hello_x%");
        assert_eq!(resolve(c, "%custom_nope%"), "%custom_nope%");
    }

    #[test]
    fn scalars_are_accepted_as_text_and_unicode_survives() {
        let c = r#"
            [[custom.placeholder]]
            id = "n"
            value = 42
            [[custom.placeholder]]
            id = "u"
            value = "Grüße 🌍 日本語"
        "#;
        assert_eq!(resolve(c, "%custom_n%|%custom_u%"), "42|Grüße 🌍 日本語");
    }

    #[test]
    fn format_translates_colors_by_default() {
        let c = r#"
            [[custom.placeholder]]
            id = "tag"
            type = "format"
            template = "&a[{player_name}]&r"
            [[custom.placeholder]]
            id = "raw"
            type = "format"
            template = "&a[x]"
            colors = false
            [[custom.placeholder]]
            id = "plain"
            value = "&bx"
        "#;
        assert_eq!(resolve(c, "%custom_tag%"), "§a[Steve]§r");
        assert_eq!(resolve(c, "%custom_raw%"), "&a[x]");
        assert_eq!(resolve(c, "%custom_plain%"), "&bx");
    }

    #[test]
    fn list_index_count_and_modes() {
        let c = r#"
            [[custom.placeholder]]
            id = "tips"
            type = "list"
            mode = "index"
            index = "{player_level}"
            values = ["a", "b", "c", "d", "e"]
            [[custom.placeholder]]
            id = "rnd"
            type = "list"
            mode = "random"
            values = ["x", "y"]
            [[custom.placeholder]]
            id = "cyc"
            type = "list"
            interval_ms = 100000
            values = ["p", "q"]
        "#;
        assert_eq!(resolve(c, "%custom_tips%"), "d");
        assert_eq!(resolve(c, "%custom_tips_1%|%custom_tips_5%"), "a|e");
        assert_eq!(resolve(c, "[%custom_tips_6%][%custom_tips_0%]"), "[][]");
        assert_eq!(resolve(c, "%custom_tips_count%"), "5");
        assert_eq!(resolve(c, "%custom_tips_1.5%"), "%custom_tips_1.5%");
        assert_eq!(resolve(c, "%custom_tips_abc%"), "%custom_tips_abc%");
        for _ in 0..20 {
            let r = resolve(c, "%custom_rnd%");
            assert!(r == "x" || r == "y", "{r}");
        }
        let cyc = resolve(c, "%custom_cyc%");
        assert!(cyc == "p" || cyc == "q");
    }

    #[test]
    fn list_resolves_nested_placeholders_in_values() {
        let c = r#"
            [[custom.placeholder]]
            id = "l"
            type = "list"
            mode = "index"
            values = ["Hi {player_name}"]
        "#;
        assert_eq!(resolve(c, "%custom_l%"), "Hi Steve");
    }

    #[test]
    fn animation_frames_and_aliases() {
        let c = r#"
            [[custom.placeholder]]
            id = "spin"
            type = "animation"
            interval_ticks = 20
            frames = ["|", "/", "-", "\\"]
        "#;
        let frame = resolve(c, "%custom_spin%");
        assert!(["|", "/", "-", "\\"].contains(&frame.as_str()), "{frame}");
        assert_eq!(resolve(c, "%custom_spin_count%"), "4");
        assert_eq!(resolve(c, "%custom_spin_2%"), "/");
        let n: usize = resolve(c, "%custom_spin_frame%").parse().unwrap();
        assert!((1..=4).contains(&n));
    }

    const COND: &str = r#"
        [[custom.placeholder]]
        id = "rank"
        type = "conditional"
        else = "newbie"
        [[custom.placeholder.rules]]
        if = "{player_level} >= 8"
        then = "veteran"
        [[custom.placeholder.rules]]
        all = ["{player_level} > 3", "{player_name} startswith Ste"]
        then = "regular"
        [[custom.placeholder.rules]]
        any = ["{player_name} == nobody", "{player_name} contains \"EVE\""]
        then = "case-sensitive miss"
    "#;

    #[test]
    fn conditional_rules_in_order_with_else() {
        assert_eq!(resolve(COND, "%custom_rank%"), "regular");
        let r = registry(COND);
        assert_eq!(
            r.resolve_all(Some(uuid(2)), None, "%custom_rank%"),
            "veteran"
        );
        // Console: nothing resolves without a player, so the else applies.
        assert_eq!(r.resolve_all(None, None, "%custom_rank%"), "newbie");
        assert_eq!(resolve(COND, "%custom_rank_x%"), "%custom_rank_x%");
    }

    #[test]
    fn conditional_operators_and_numbers() {
        let c = r#"
            [[custom.placeholder]]
            id = "t"
            type = "conditional"
            [[custom.placeholder.rules]]
            if = "{player_ping} != 40"
            then = "ne"
            [[custom.placeholder.rules]]
            if = "!{player_name} == Steve"
            then = "not-steve"
            [[custom.placeholder.rules]]
            if = "10 > 9"
            then = "numeric-not-text"
        "#;
        assert_eq!(resolve(c, "%custom_t%"), "numeric-not-text");
        let c2 = r#"
            [[custom.placeholder]]
            id = "t"
            type = "conditional"
            [[custom.placeholder.rules]]
            if = "{player_name} endswith ve"
            then = "ends"
        "#;
        assert_eq!(resolve(c2, "[%custom_t%]"), "[ends]");
        let c3 = r#"
            [[custom.placeholder]]
            id = "t"
            type = "conditional"
            [[custom.placeholder.rules]]
            if = "abc < abd"
            then = "text-order-false"
            [[custom.placeholder.rules]]
            if = "1.0 == 1"
            then = "equal-numbers"
        "#;
        assert_eq!(resolve(c3, "%custom_t%"), "equal-numbers");
        let c4 = r#"
            [[custom.placeholder]]
            id = "t"
            type = "conditional"
            [[custom.placeholder.rules]]
            if = "yes"
            then = "on"
            [[custom.placeholder]]
            id = "u"
            type = "conditional"
            [[custom.placeholder.rules]]
            if = "!yes"
            then = "on"
            [[custom.placeholder]]
            id = "q"
            type = "conditional"
            [[custom.placeholder.rules]]
            if = "\"\" == \"\""
            then = "empty-equals"
        "#;
        assert_eq!(
            resolve(c4, "%custom_t%[%custom_u%]%custom_q%"),
            "on[]empty-equals"
        );
    }

    #[test]
    fn map_with_input_suffix_default_and_case() {
        let c = r#"
            [[custom.placeholder]]
            id = "m"
            type = "map"
            input = "{player_name}"
            default = "guest"
            [custom.placeholder.cases]
            steve = "S"
            Alex = "A"
            [[custom.placeholder]]
            id = "s"
            type = "map"
            ignore_case = false
            [custom.placeholder.cases]
            Yes = "Y"
        "#;
        assert_eq!(resolve(c, "%custom_m%"), "S");
        assert_eq!(resolve(c, "%custom_m_x%"), "%custom_m_x%");
        assert_eq!(
            resolve(c, "%custom_s_Yes%|%custom_s_yes%|%custom_s%"),
            "Y||"
        );
        let r = registry(c);
        assert_eq!(r.resolve_all(None, None, "%custom_m%"), "guest");
    }

    #[test]
    fn a_placeholder_that_refers_to_itself_ends() {
        let c = r#"
            [[custom.placeholder]]
            id = "loop"
            value = "(%custom_loop%)"
            [[custom.placeholder]]
            id = "a"
            value = "a{custom_b}"
            [[custom.placeholder]]
            id = "b"
            value = "b{custom_a}"
        "#;
        let out = resolve(c, "%custom_loop%");
        assert!(
            out.starts_with("((") && out.contains("%custom_loop%"),
            "{out}"
        );
        let out = resolve(c, "%custom_a%");
        assert!(out.starts_with("abab"), "{out}");
        assert!(out.len() < 64, "{out}");
        let (_, warnings) = defs(c);
        assert!(
            warnings.iter().any(|w| w.contains("refers to itself")),
            "{warnings:?}"
        );
    }

    #[test]
    fn bad_entries_warn_and_do_not_fail() {
        let (ok, warnings) = defs(
            r#"
            [[custom.placeholder]]
            id = "good"
            value = "x"
            [[custom.placeholder]]
            id = "under_score"
            value = "x"
            [[custom.placeholder]]
            id = "weird!"
            value = "x"
            [[custom.placeholder]]
            id = "nokind"
            type = "script"
            [[custom.placeholder]]
            id = "novalue"
            [[custom.placeholder]]
            id = "list0"
            type = "list"
            values = []
            [[custom.placeholder]]
            id = "list1"
            type = "list"
            values = "text"
            [[custom.placeholder]]
            id = "badmode"
            type = "list"
            mode = "shuffle"
            values = ["a"]
            [[custom.placeholder]]
            id = "badint"
            type = "animation"
            interval_ms = 1
            frames = ["a"]
            [[custom.placeholder]]
            id = "bothint"
            type = "animation"
            interval_ms = 100
            interval_ticks = 2
            frames = ["a"]
            [[custom.placeholder]]
            id = "table"
            value = { a = 1 }
            [[custom.placeholder]]
            id = "extra"
            value = "x"
            bogus = 1
            "#,
        );
        let ids: Vec<&str> = ok.iter().map(Definition::id).collect();
        assert_eq!(ids, ["good", "extra"]);
        assert_eq!(warnings.len(), 11, "{warnings:#?}");
        assert!(warnings.iter().any(|w| w.contains("bogus")));
    }

    #[test]
    fn bad_conditions_are_rejected_at_load() {
        for bad in ["{x} = 3", "{x} => 3", "", "   ", "!"] {
            let c = format!(
                "[[custom.placeholder]]\nid=\"c\"\ntype=\"conditional\"\n\
                 [[custom.placeholder.rules]]\nif = {bad:?}\nthen = \"y\"\n"
            );
            let (ok, w) = defs(&c);
            assert!(ok.is_empty(), "{bad:?} should be rejected");
            assert_eq!(w.len(), 1, "{bad:?}: {w:?}");
        }
        for bad_rule in [
            "then = \"y\"",
            "if = \"a == a\"",
            "if = \"a == a\"\nall = [\"b == b\"]\nthen = \"y\"",
            "if = \"a == a\"\nthen = \"y\"\nwhy = 1",
            "all = []\nthen = \"y\"",
            "all = [[1]]\nthen = \"y\"",
        ] {
            let c = format!(
                "[[custom.placeholder]]\nid=\"c\"\ntype=\"conditional\"\n\
                 [[custom.placeholder.rules]]\n{bad_rule}\n"
            );
            let (ok, w) = defs(&c);
            assert!(ok.is_empty() && w.len() == 1, "{bad_rule}: {w:?}");
        }
    }

    #[test]
    fn huge_definitions_are_limited() {
        let long = "x".repeat(MAX_TEXT_CHARS + 1);
        let (ok, w) = defs(&format!(
            "[[custom.placeholder]]\nid=\"a\"\nvalue=\"{long}\"\n\
             [[custom.placeholder]]\nid=\"b\"\nvalue=\"{}\"\n",
            "y".repeat(MAX_TEXT_CHARS)
        ));
        assert_eq!(ok.len(), 1);
        assert_eq!(w.len(), 1);

        let many: Vec<String> = (0..=MAX_ENTRIES).map(|i| format!("\"v{i}\"")).collect();
        let (ok, w) = defs(&format!(
            "[[custom.placeholder]]\nid=\"a\"\ntype=\"list\"\nvalues=[{}]\n",
            many.join(",")
        ));
        assert!(ok.is_empty() && w.len() == 1, "{w:?}");

        let mut text = String::new();
        for i in 0..MAX_DEFINITIONS + 5 {
            text.push_str(&format!(
                "[[custom.placeholder]]\nid=\"p{i}\"\nvalue=\"x\"\n"
            ));
        }
        let (ok, w) = defs(&text);
        assert_eq!(ok.len(), MAX_DEFINITIONS);
        assert_eq!(w.len(), 1);

        let conds: Vec<String> = (0..=MAX_CONDITIONS)
            .map(|_| "\"a == a\"".to_owned())
            .collect();
        let (ok, _) = defs(&format!(
            "[[custom.placeholder]]\nid=\"c\"\ntype=\"conditional\"\n\
             [[custom.placeholder.rules]]\nall=[{}]\nthen=\"y\"\n",
            conds.join(",")
        ));
        assert!(ok.is_empty());
    }

    #[test]
    fn duplicate_case_keys_warn() {
        let (ok, w) = defs(
            r#"
            [[custom.placeholder]]
            id = "m"
            type = "map"
            input = "x"
            [custom.placeholder.cases]
            A = "1"
            a = "2"
            "#,
        );
        assert_eq!(ok.len(), 1);
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn placeholders_are_listed_and_not_persistent() {
        let r = registry(
            r#"
            [[custom.placeholder]]
            id = "b"
            value = "x"
            [[custom.placeholder]]
            id = "a"
            type = "list"
            values = ["x"]
            "#,
        );
        let info = r.info("custom").unwrap();
        assert!(!info.persist);
        assert_eq!(
            info.placeholders,
            [
                "%custom_a%",
                "%custom_a_<n>%",
                "%custom_a_count%",
                "%custom_b%"
            ]
        );
    }

    #[test]
    fn no_custom_entries_gives_an_empty_expansion() {
        let (custom, warnings) = Custom::from_settings(&Settings::default());
        assert!(custom.is_empty() && warnings.is_empty());
        assert_eq!(custom.len(), 0);
        assert_eq!(resolve("", "%custom_x%"), "%custom_x%");
    }

    #[test]
    fn id_rules() {
        for ok in ["a", "a.b-c", "x1", &"a".repeat(MAX_ID_LEN)] {
            assert!(valid_id(ok), "{ok}");
        }
        for bad in ["", "A", "a_b", "a b", "ä", &"a".repeat(MAX_ID_LEN + 1)] {
            assert!(!valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn random_stays_in_range() {
        assert_eq!(random_below(0), 0);
        assert_eq!(random_below(1), 0);
        for _ in 0..200 {
            assert!(random_below(3) < 3);
        }
    }

    #[test]
    fn kind_names() {
        let (ok, _) = defs("[[custom.placeholder]]\nid=\"a\"\nvalue=\"x\"\n");
        assert_eq!(ok[0].kind_name(), "static");
    }
}
