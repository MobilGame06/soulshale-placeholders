# Util expansions

`math`, `formatter`, `string`, `progress`, `changeoutput`, `random`. Code: `src/expansions/util/`.

Common rules

* `_` separates parameters. The LAST parameter of a placeholder is free text and may contain `_`;
  the parameters before it must not. Placeholders that end in a number have no free text.
* In the other text parameters (needle, separator, replacement, pad character, symbols) write
  `<underscore>` for `_` and `<space>` for a space.
* Nested `{...}` placeholders are resolved before the expansion sees the parameters. A `%` that is
  left is resolved by the expansion itself.
* Malformed input answers nothing (the text stays as written) unless the table says otherwise.
* Text positions are characters, not bytes. Output made by `repeat` and `pad` is capped at 4096
  characters; larger requests answer nothing.
* Numbers are plain decimals (`12`, `-3.5`, `1e3`); `nan`, `inf` and blanks are not numbers.
* Rounding modes (`<mode>`): `up` (away from zero), `down` (towards zero), `ceiling`, `floor`,
  `halfup`, `halfdown`, `halfeven`. Names with `_` are not usable. Ties are detected with a small
  tolerance, so `2.675` rounds half up to `2.68`.

Research note: the PlaceholderAPI return values are UNVERIFIED in `docs/research/01`. Where the
research gives only the syntax, the behaviour below is a documented decision.

## math

| Placeholder | Result |
|---|---|
| `%math_<expression>%` | The value. A whole number prints without decimals; anything else with at most 3 decimals, trailing zeros removed (`1/3` is `0.333`, `0.5+0.5` is `1`). |
| `%math_<precision>_<expression>%` | Exactly `precision` decimals (0 to 15): `%math_2_5%` is `5.00`, `%math_0_2.5%` is `3`. |
| `%math_<precision>:<mode>_<expression>%` | Same with a rounding mode, `%math_0:floor_2.9%` is `2`. `%math_:floor_<expr>%` keeps the default 3 places. Default mode is `halfup`. |

The option head is taken only if it is 1 or 2 digits, optionally `:<mode>`; so `%math_3_1+1%` is
precision 3 and `%math_2+2%` is an expression. An expression never contains `_`.

Syntax: numbers (`12`, `1.5`, `.5`, `1e3`), `+ - * / % ^`, parentheses, unary `+ -`, whitespace
anywhere, constants `pi e tau inf`, functions (case-insensitive):
`abs floor ceil ceiling trunc sqrt cbrt sin cos tan asin acos atan sinh cosh tanh log (base 10) log10
log2 ln exp radians degrees sign round(x[,places]) pow(x,y) atan2(y,x) hypot(x,y) mod(x,y)
(non-negative result) min max sum avg (1 to 16 arguments) clamp(x,lo,hi)`.
Precedence from low to high: `+ -`, `* / %`, unary minus, `^`. `^` is right associative
(`2^3^2` is 512) and binds tighter than unary minus (`-2^2` is `-4`); `2^-1` works. `%` follows
the dividend's sign (`-10%4` is `-2`). Angles are radians.

Answers for failures (text, not "nothing"): `Invalid expression` (syntax, unknown name, wrong
argument count, non-ASCII text, longer than 512 bytes, nested deeper than 64); `Division by zero`
(`/` or `%` by 0, `0^-1`, `mod(x,0)`); `NaN` (`sqrt(-1)`, `ln(-1)`); `Infinity` / `-Infinity`
(overflow such as `1e308*10`, `ln(0)`). Empty expression: not answered.
Limits: length 512, depth 64 (parentheses, function calls and `^` chains), 16 function arguments.
Long unary chains and long `+` chains are iterative and cost no stack.

## formatter

| Placeholder | Result / example |
|---|---|
| `number_format_<n>` | Grouped, up to 2 decimals: `1234567.891` -> `1,234,567.89` |
| `number_format_<locale>:<pattern>_<n>` | Java-style pattern of `# 0 , .` (rounds half even). `de:#,##0.00` -> `1.234,50`. Locales: `de es it nl pt tr da id el` (`.` and `,`), `fr ru pl cs sv fi nb no sk hu bg` (no-break space and `,`), anything else `en`. `:<pattern>` alone means `en`. Bad pattern: nothing |
| `number_from:<unit>_to:<unit>_<n>` | Time unit conversion, truncated toward zero like Java `TimeUnit`: `from:hours_to:minutes_2` -> `120`. Units: `nanoseconds microseconds milliseconds seconds minutes hours days weeks ticks` (singular, plural, `ns us ms s min h d w`) |
| `number_round_<n>` | Round half up to a whole number |
| `number_round_<p>[:<mode>]_<n>` | `p` decimals (fixed): `round_2_3.14159` -> `3.14`, `round_2_3` -> `3.00`; `round_:floor_2.9` -> `2` |
| `number_shorten_<n>` | `1234` -> `1.2k`, `2500000` -> `2.5m`; suffixes `k m b t q`; 1 decimal, zeros trimmed; `999999` -> `1m` |
| `number_shorten_<mode>_<n>`, `number_shorten_<p>[:<mode>]_<n>` | Another rounding mode or precision: `shorten_2_1234` -> `1.23k` |
| `number_time_<n>`, `number_time_<unit>_<n>`, `time_<n>`, `time_<unit>_<n>` | Duration `1d 2h 3m 4s` from seconds (or the unit), zero units skipped, `0s`, negative with `-` |
| `clock_<n>`, `clock_<unit>_<n>` | `mm:ss` or `h:mm:ss` |
| `roman_<n>` | 1 to 3999, else nothing |
| `ordinal_<n>` | `1st 2nd 3rd 4th 11th 21st`, whole numbers, negatives keep the sign |
| `text_uppercase_<text>`, `text_lowercase_<text>` | Unicode case change |
| `text_length_<text>` | Characters |
| `text_capitalize_<text>` | First letter of the text. Options as first word: `first` (default), `words` / `all` (each word, rest untouched), `fully` / `title` (each word, rest lowered). Words end at whitespace or `-` |
| `text_title_<text>` | Same as `capitalize_fully` |
| `text_replace_<target>_<replacement>_<text>` | Replaces all; empty replacement allowed (`a__text`), empty target: nothing; use `<underscore>`/`<space>` in the first two |
| `text_substring_<start>[:<end>]_<text>` | `[start, end)` in characters, end optional, out of range is clamped; `0:3`, `2`, `2:`, `:2`; negative or non-numeric: nothing |

A text that starts with `first_`, `words_`, `all_`, `fully_` or `title_` after `text_capitalize_`
is read as an option; use `first_` explicitly to avoid that.

## string

`<text>` is the last parameter and may contain `_`.

| Placeholder | Result |
|---|---|
| `length_<text>` | Number of characters (`%string_length%` is `0`) |
| `substring_<start>_<end>_<text>` | Characters `[start, end)`; clamped; `start >= end` gives empty |
| `replace_<from>_<to>_<text>` | Replace all; empty `<to>` allowed, empty `<from>` answers nothing; long results (> 65536 bytes) answer nothing |
| `contains_<needle>_<text>`, `starts_with_<prefix>_<text>`, `ends_with_<suffix>_<text>` | The configured yes/no words (`[format] true_text` / `false_text`), case sensitive |
| `index_of_<needle>_<text>`, `last_index_of_<needle>_<text>` | Character index or `-1` |
| `count_<needle>_<text>` | Non-overlapping occurrences; empty needle: nothing |
| `reverse_<text>`, `trim_<text>`, `upper_<text>`, `lower_<text>` | As named |
| `pad_left_<length>_<char>_<text>`, `pad_right_<length>_<char>_<text>` | Fill to `length` (0 to 4096); the text is kept if already longer; `<char>` is one character or empty (space) |
| `repeat_<times>_<text>` | Repeat; result over 4096 characters answers nothing; empty text gives empty |
| `split_<separator>_<index>_<text>` | Part number `index` (from 0), empty if there is none; empty separator: nothing |

## progress

Bars use `&` colour codes; the text API turns them into colours. A bar is `length` cells (default
10): completed cells, one progress cell when the value falls inside a cell, then remaining cells.
Values are clamped to the bar, so over 100% shows a full bar and below 0 an empty one.

| Placeholder | Result |
|---|---|
| `bar_<value>[_<option>...]` | Bar of `value / max` (max default 100). Options: `c:<symbol>` completed, `p:<symbol>` progress cell, `r:<symbol>` remaining (defaults `|`), `l:<length>` 1 to 256, `m:<max>` > 0, `cc:` `pc:` `rc:` colour codes (defaults `&a` `&e` `&c`, empty means none), `fullbar:<text>` shown instead of a full bar. Symbols are 1 to 8 chars; `<underscore>`, `<space>` allowed. Unknown option: nothing |
| `<current>_<max>[_<length>[_<fill>[_<empty>]]]` | Positional shorthand; `fill` is used for completed and progress cells |
| `percent_<value>[_m:<max>]` | Rounded percent, not clamped: `45` |
| `percentage_<value>[_m:<max>]` | `45%` |
| `fraction_<value>[_m:<max>]` | `0.45` (up to 4 decimals) |

Example: `%progress_bar_55%` -> `&a|||||&e|&c||||`.

## changeoutput

`%changeoutput_<options>_input:<input>_matcher:<matcher>_ifmatch:<then>_else:<otherwise>[_matcherror:<text>]%`

* Keys `input`, `matcher`, `ifmatch`, `else`, `matcherror` in any order, each at most once. A value
  runs to the next `_<key>:` marker, so values may contain `_` and `:` but not those marker texts.
* `input` and `matcher` are required; a missing `ifmatch` / `else` is empty text.
* Options before the first key, joined by `_`: one comparison of `equals` (default), `!equals`
  (`notequals`), `contains`, `!contains`, `startswith`, `endswith`, `>=`, `>`, `<=`, `<`,
  `ranged`; plus flags `ignorecase`, `ignorecolor` (strips `&`/`§` codes from both sides).
* Numeric comparisons need numbers on both sides; `ranged` takes `<min>..<max>` inclusive, either
  side optional (`..10`, `5..`). If a side is not numeric the `matcherror` text is answered when
  given (may be empty), otherwise nothing.
* `regex` / `matches` and unknown or repeated comparison options answer nothing: there is no
  regular expression engine.
* Example: `%changeoutput_>=_input:{player_level}_matcher:10_ifmatch:&aReady_else:&cLocked%`.

## random

| Placeholder | Result |
|---|---|
| `<min>_<max>` | Integer from `min` to `max` inclusive; swapped if reversed; full `i64` range works |
| `<a>,<b>,<c>` | One item (items may be empty or contain `_`); tried only if the text is not `<int>_<int>` |
| `decimal_<min>_<max>[_<decimals>]` | Decimal, 2 places by default (0 to 10) |
| `chance_<percent>` | The yes/no word; yes with that probability (`>= 100` always, `<= 0` never) |

xorshift64* seeded from the clock and process id; `Random::with_seed` is deterministic for tests.
Not for security.
