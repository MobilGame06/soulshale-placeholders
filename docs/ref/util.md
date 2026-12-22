# Util expansions: `math`, `formatter`, `string`, `progress`, `changeoutput`, `random`

Pure text and number work on the parameters of the placeholder. None of them needs a player, an optional
provider or the snapshot, so they never depend on `snapshot.refresh_ticks`; they are computed on every
request. Code: `src/expansions/util/`. Author `Soulshale`, version `1.0.0` (the crate version), all persistent.
The index of all namespaces is [PLACEHOLDERS.md](../PLACEHOLDERS.md).

This page lists 53 placeholders, exactly the entries `/papi info <expansion>` prints: `math` 3, `formatter` 20,
`string` 17, `progress` 7, `changeoutput` 2, `random` 4. Forms that the code accepts but `/papi info` does not
list are marked "(not listed)" in the row they belong to.

## How to read the tables

* **Unresolved** means the text stays as written. A failure that the table calls an *answer* (math) is printed
  as text instead.
* All example outputs were computed with the real functions (unit-test registry, default settings).
* There is no player dependency anywhere on this page, so the "needs player / provider / age" columns of the
  other pages are omitted: every row is `player: no`, `provider: no`, `age: live`.

## Rules for all six expansions

* `_` separates parameters. The LAST parameter of a placeholder is free text and may contain `_`; the
  parameters before it must not. Placeholders that end in a number have no free text.
* In the other text parameters (needle, separator, replacement, pad character, symbols) you can write
  `<underscore>` for `_` and `<space>` for a space. This works in `formatter` and `string` and in the symbols
  of `progress`. It does **not** work in `changeoutput`.
* A placeholder cannot contain white space when you type it: `%string_trim_ hi %` is not a placeholder. Text
  with spaces reaches these expansions through a nested placeholder (`%string_trim_{some_placeholder}%`), whose
  value is inserted before the expansion runs, or through `<space>` where it is allowed.
* Nested `{...}` placeholders are resolved before the expansion sees the parameters. A `%` that is left is
  resolved by the expansion itself (`formatter`, `string`, `random` and `changeoutput` do that).
* Malformed input answers nothing (the text stays as written) unless the table says otherwise.
* Text positions are characters, not bytes. Output made by `repeat` and `pad` is capped at 4096 characters;
  larger requests answer nothing.
* Numbers are plain decimals (`12`, `-3.5`, `1e3`); `nan`, `inf` and blanks are not numbers (except `inf` as a
  constant inside `math`).
* Rounding modes (`<mode>`): `up` (away from zero), `down` (towards zero), `ceiling`, `floor`, `halfup`,
  `halfdown`, `halfeven`. Ties are detected with a small tolerance, so `2.675` rounds half up to `2.68`.

## math

Evaluates an arithmetic expression. 3 placeholders.

| Placeholder | Parameters | Returns | Failure | Example |
|---|---|---|---|---|
| `%math_<expression>%` | An expression without `_` | The value. A whole number prints without decimals; anything else with at most 3 decimals, trailing zeros removed | See "Answers for failures" below. An empty expression is unresolved | `%math_1/3%` gives `0.333`; `%math_0.5+0.5%` gives `1`; `%math_{player_ping}*2%` gives `84` |
| `%math_<precision>_<expression>%` | `precision` 1 or 2 digits, 0 to 15 (more is capped to 15) | Exactly `precision` decimals, mode `halfup` | as above | `%math_2_5%` gives `5.00`; `%math_0_2.5%` gives `3`; `%math_3_1+1%` gives `2.000` |
| `%math_<precision>:<mode>_<expression>%` | as above, plus a rounding mode. `precision` may be left out (`:floor`) and then stays at the default 3 places | Same with the mode | as above | `%math_0:floor_2.9%` gives `2`; `%math_:floor_1/3%` gives `0.333`; `%math_0:halfeven_2.5%` gives `2` |

The option head is taken only if it is 1 or 2 digits, optionally followed by `:<mode>`. So `%math_3_1+1%` is
precision 3 and `%math_2+2%` is an expression (`4`).

Expression syntax:

* Numbers: `12`, `1.5`, `.5`, `1e3`. Whitespace is allowed anywhere (only reachable through a nested value).
* Operators: `+ - * / % ^`, parentheses, unary `+ -`. `%` is the remainder and follows the dividend's sign
  (`-10%4` is `-2`). A `%` operator cannot be written inside a `%...%` placeholder because the `%` ends it:
  use the bracket form `{math_-10%4}`.
* Precedence from low to high: `+ -`, `* / %`, unary minus, `^`. `^` is right associative (`2^3^2` is `512`)
  and binds tighter than unary minus (`-2^2` is `-4`); `2^-1` is `0.5`.
* Constants (case-insensitive): `pi`, `e`, `tau`, `inf`.
* Functions (case-insensitive): `abs floor ceil ceiling trunc sqrt cbrt sin cos tan asin acos atan sinh cosh
  tanh log` (base 10) `log10 log2 ln exp radians degrees sign round(x[,places]) pow(x,y) atan2(y,x)
  hypot(x,y) mod(x,y)` (non-negative result) `min max sum avg` (1 to 16 arguments) `clamp(x,lo,hi)`. Angles are
  radians.
* Limits: length 512 bytes, depth 64 (parentheses, function calls and `^` chains), 16 function arguments. Long
  unary and `+` chains are iterative and cost no stack.

Answers for failures (text, not "nothing"):

| Answer | When |
|---|---|
| `Invalid expression` | Syntax error, unknown name, wrong argument count, non-ASCII text, longer than 512 bytes, nested deeper than 64. Example: `%math_foo%`, `%math_1+%` |
| `Division by zero` | `/` or `%` by 0, `0^-1`, `mod(x,0)`. Example: `%math_1/0%` |
| `NaN` | `sqrt(-1)`, `ln(-1)` |
| `Infinity` / `-Infinity` | Overflow such as `1e308*10`, `10^400`, `ln(0)`, the constant `inf` |

More verified results: `%math_2^3^2%` is `512`, `%math_-2^2%` is `-4`, `%math_sqrt(16)+max(1,2,3)%` is `7`,
`%math_round(2.675,2)%` is `2.68`, `%math_clamp(15,0,10)%` is `10`, `%math_pi%` is `3.142`,
`%math_mod(-1,5)%` is `4`, `%math_log(100)%` is `2`, `%math_atan2(1,1)%` is `0.785`,
`%math_degrees(pi)%` is `180`, `%math_avg(1,2,3,4)%` is `2.5`, `%math_0:ceiling_-2.1%` is `-2`,
`%math_0:down_-2.9%` is `-2`.

## formatter

Formats numbers, durations and text. 20 placeholders. The names follow the PlaceholderAPI `formatter`
expansion; `time`, `clock`, `roman` and `ordinal` are additions. Parameters of the form `<n>` are plain
decimals.

| Placeholder | Parameters | Returns | Failure | Example |
|---|---|---|---|---|
| `%formatter_number_format_<number>%` | A number | Grouped with `,`, up to 2 decimals | Not a number: unresolved | `%formatter_number_format_1234567.891%` gives `1,234,567.89` |
| `%formatter_number_format_<locale>:<pattern>_<number>%` | `locale` (may be empty = `en`), `pattern` of `# 0 , .` (Java `DecimalFormat` subset, at most 32 characters, rounds half even) | The number in the pattern with the locale's separators. Locales: `de es it nl pt tr da id el` use `.` and `,`; `fr ru pl cs sv fi nb no sk hu bg` use a no-break space and `,`; anything else `en` | Bad pattern or number: unresolved | `%formatter_number_format_de:#,##0.00_1234.5%` gives `1.234,50`; `...fr:#,##0.00_1234.5%` gives `1 234,50`; `...:#,##0.00_1234.5%` gives `1,234.50`; `...en:0000_42%` gives `0042` |
| `%formatter_number_from:<unit>_to:<unit>_<number>%` | Two time units, a number | Unit conversion, truncated toward zero like Java `TimeUnit`. Units: `nanoseconds microseconds milliseconds seconds minutes hours days weeks ticks` in singular or plural, plus `ns us ms s sec min h d w` | Unknown unit or number: unresolved | `from:hours_to:minutes_2` gives `120`; `from:ticks_to:seconds_100` gives `5`; `from:days_to:hours_1.5` gives `36`; `from:minutes_to:hours_90` gives `1` |
| `%formatter_number_round_<number>%` | A number | Rounded half up to a whole number | Not a number: unresolved | `%formatter_number_round_3.5%` gives `4` |
| `%formatter_number_round_<precision>[:<rounding>]_<number>%` | `precision` (decimals, may be empty before `:`), optional mode | Fixed decimals: `round_2_3.14159` gives `3.14`, `round_2_3` gives `3.00`; `round_:floor_2.9` gives `2`; `round_0:halfeven_2.5` gives `2` | A mode alone (`round_halfeven_2.5`) is not an option head: unresolved | `%formatter_number_round_2_3.14159%` gives `3.14` |
| `%formatter_number_shorten_<number>%` | A number | With a suffix `k m b t q`, 1 decimal, zeros trimmed, half up. A value that rounds to 1000 moves up one suffix | Not a number: unresolved | `1234` gives `1.2k`; `2500000` gives `2.5m`; `1500000000` gives `1.5b`; `999999` gives `1m`; `-1234` gives `-1.2k`; `999` gives `999` |
| `%formatter_number_shorten_<precision\|rounding>_<number>%` | Decimals (`2`, `2:floor`) or a mode alone (`floor`) | Same with that precision / mode | as above | `shorten_2_1234` gives `1.23k`; `shorten_floor_1999` gives `1.9k`; `shorten_0_1500` gives `2k` |
| `%formatter_number_time_<number>%` | Seconds | Duration `1d 2h 3m 4s`, zero units skipped, `0s`, negative with a leading `-`. Fractions are dropped | Not a number: unresolved | `%formatter_number_time_93784%` gives `1d 2h 3m 4s`; `...time_0%` gives `0s`; `...time_-65%` gives `-1m 5s` |
| `%formatter_number_time_<unit>_<number>%` | The unit of the number (same unit names as `number_from`) | Same, the number read in that unit | Unknown unit: unresolved | `...time_minutes_90%` gives `1h 30m`; `...time_ticks_100%` gives `5s` |
| `%formatter_time_<seconds>%` | Seconds | Same as `number_time`. Also accepts `%formatter_time_<unit>_<n>%` (not listed): `%formatter_time_milliseconds_1500%` gives `1s` | as above | `%formatter_time_3725%` gives `1h 2m 5s` |
| `%formatter_clock_<seconds>%` | Seconds | `mm:ss`, or `h:mm:ss` from one hour. Also `%formatter_clock_<unit>_<n>%` (not listed). Negative values get a leading `-` | Not a number: unresolved | `%formatter_clock_65%` gives `01:05`; `...clock_3725%` gives `1:02:05`; `...clock_minutes_90%` gives `1:30:00`; `...clock_ticks_1200%` gives `01:00`; `...clock_86400%` gives `24:00:00` |
| `%formatter_roman_<number>%` | A whole number | Roman numeral | Outside 1 to 3999 or not whole: unresolved | `%formatter_roman_1994%` gives `MCMXCIV`; `...roman_3999%` gives `MMMCMXCIX`; `...roman_0%` is unresolved |
| `%formatter_ordinal_<number>%` | A whole number | `1st 2nd 3rd 4th`, `11th 12th 13th`, `21st`, `112th`. Negatives keep the sign | Not whole: unresolved | `%formatter_ordinal_21%` gives `21st`; `...ordinal_-2%` gives `-2nd`; `...ordinal_1.5%` is unresolved |
| `%formatter_text_capitalize_[option_]<text>%` | Optional `option` as first word: `first` (default), `words` or `all`, `fully` or `title`; then the text | `first`: first letter of the text. `words`/`all`: first letter of each word, the rest untouched. `fully`/`title`: each word, the rest lower-cased. Words end at white space or `-` | None (empty text gives empty) | With the text `hello bIG world`: `capitalize_` gives `Hello bIG world`; `capitalize_words_` gives `Hello BIG World`; `capitalize_fully_` gives `Hello Big World` |
| `%formatter_text_title_<text>%` | Text | Same as `capitalize_fully` | None | `hello bIG-world` gives `Hello Big-World` |
| `%formatter_text_length_<text>%` | Text | Number of characters | None | `%formatter_text_length_héllo%` gives `5` |
| `%formatter_text_lowercase_<text>%` | Text | Unicode lower case | None | `%formatter_text_lowercase_HeLLo%` gives `hello` |
| `%formatter_text_uppercase_<text>%` | Text | Unicode upper case | None | `hello world` gives `HELLO WORLD` |
| `%formatter_text_replace_<target>_<replacement>_<text>%` | `target` and `replacement` take `<underscore>` / `<space>`; `replacement` may be empty (`a__text`) | Replaces all occurrences | Empty target: unresolved. A result over 65536 bytes: unresolved | `%formatter_text_replace_l_L_hello%` gives `heLLo`; `...replace_<underscore>_<space>_a_b_c%` gives `a b c` |
| `%formatter_text_substring_<start>[:<end>]_<text>%` | `0:3`, `2`, `2:` or `:2` (characters, `end` excluded) | The part, clamped to the text | Negative or not a number: unresolved | `...substring_0:3_abcdef%` gives `abc`; `...substring_2_abcdef%` gives `cdef`; `...substring_:2_abcdef%` gives `ab`; `...substring_5_abc%` gives an empty answer |

Note: a text that starts with `first_`, `words_`, `all_`, `fully_` or `title_` after `text_capitalize_` is read
as an option; write `first_` yourself to avoid that (`%formatter_text_capitalize_first_hello%` gives `Hello`).
Because a typed placeholder holds no spaces, the capitalize and case examples above use a nested value that
contains spaces.

## string

Text operations. 17 placeholders. `<text>` is the last parameter and may contain `_`.

| Placeholder | Parameters | Returns | Failure | Example |
|---|---|---|---|---|
| `%string_length_<text>%` | Text | Number of characters | `%string_length%` and `%string_length_%` give `0` | `%string_length_hello_world%` gives `11` |
| `%string_substring_<start>_<end>_<text>%` | Positions in characters | Characters `[start, end)`, clamped. `start >= end` gives an empty answer | Not numbers or negative: unresolved | `%string_substring_1_3_abcdef%` gives `bc`; `...substring_5_2_abcdef%` gives an empty answer |
| `%string_replace_<from>_<to>_<text>%` | `from`, `to` accept `<underscore>` / `<space>`; `to` may be empty | Replaces all | Empty `from`: unresolved. Result over 65536 bytes: unresolved | `%string_replace_a_b_banana%` gives `bbnbnb`; `%string_replace_a__banana%` gives `bnn` |
| `%string_contains_<needle>_<text>%` | Needle (case sensitive); an empty needle is always found | The yes/no word | none | `%string_contains_an_banana%` gives `yes` |
| `%string_starts_with_<prefix>_<text>%` | Prefix (case sensitive) | The yes/no word | none | `%string_starts_with_ba_banana%` gives `yes` |
| `%string_ends_with_<suffix>_<text>%` | Suffix (case sensitive) | The yes/no word | none | `%string_ends_with_na_banana%` gives `yes` |
| `%string_index_of_<needle>_<text>%` | Needle | Character index of the first hit, or `-1`. An empty needle gives `0` | none | `%string_index_of_an_banana%` gives `1`; `...index_of_zz_banana%` gives `-1` |
| `%string_last_index_of_<needle>_<text>%` | Needle | Character index of the last hit, or `-1` | none | `%string_last_index_of_an_banana%` gives `3` |
| `%string_count_<needle>_<text>%` | Needle | Non-overlapping occurrences | Empty needle: unresolved | `%string_count_an_banana%` gives `2` |
| `%string_reverse_<text>%` | Text | Reversed | none | `%string_reverse_abc%` gives `cba` |
| `%string_trim_<text>%` | Text | Without leading and trailing white space | none | a nested value `"  hi  "` gives `hi` |
| `%string_upper_<text>%` | Text | Upper case | none | `%string_upper_abc%` gives `ABC` |
| `%string_lower_<text>%` | Text | Lower case | none | `%string_lower_ABC%` gives `abc` |
| `%string_pad_left_<length>_<char>_<text>%` | `length` 0 to 4096, `char` one character or empty (space), accepts `<space>` | Padded on the left to `length`. The text is kept if it is already longer | `char` longer than one character, or a bad length: unresolved | `%string_pad_left_5_0_42%` gives `00042`; `%string_pad_left_6_<space>_ab%` gives four spaces then `ab` |
| `%string_pad_right_<length>_<char>_<text>%` | as above | Padded on the right | as above | `%string_pad_right_5_._42%` gives `42...` |
| `%string_repeat_<times>_<text>%` | `times` | The text repeated | Result over 4096 characters: unresolved. Empty text gives an empty answer | `%string_repeat_3_ab%` gives `ababab`; `%string_repeat_2000_abcd%` is unresolved |
| `%string_split_<separator>_<index>_<text>%` | `separator` accepts the aliases, `index` from 0 | Part number `index`; an empty answer if there is none | Empty separator: unresolved | `%string_split_,_1_a,b,c%` gives `b`; `...split_,_9_a,b,c%` gives an empty answer |

## progress

Text progress bars and percentages. 7 placeholders. A bar is `length` cells (default 10): completed cells, one
progress cell when the value falls inside a cell, then remaining cells. Values are clamped to the bar, so over
100% shows a full bar and below 0 an empty one. Bars carry legacy `&` colour codes; `/papi parse` and the text
API turn them into colours (`format.translate_colors`).

| Placeholder | Parameters | Returns | Failure | Example |
|---|---|---|---|---|
| `%progress_bar_<value>%` | A number; `max` is 100 | Bar with the defaults: symbol `\|`, colours `&a` completed, `&e` progress cell, `&c` remaining | Not a number: unresolved | `%progress_bar_55%` gives `&a\|\|\|\|\|&e\|&c\|\|\|\|`; `%progress_bar_100%` gives `&a\|\|\|\|\|\|\|\|\|\|`; `%progress_bar_0%` gives `&c\|\|\|\|\|\|\|\|\|\|`; `...bar_150%` equals the full bar |
| `%progress_bar_<value>_c:<symbol>_p:<symbol>_r:<symbol>_l:<length>_m:<max>%` | Options in any order: `c:` completed, `p:` progress cell, `r:` remaining (symbols 1 to 8 characters; `<underscore>` and `<space>` allowed), `l:` length 1 to 256, `m:` maximum above 0 | Bar with these symbols and size | Unknown option, bad value or out-of-range value (`l:0`, `l:300`, `m:0`, a symbol over 8 characters): unresolved | `%progress_bar_30_l:5%` gives `&a\|&e\|&c\|\|\|`; `%progress_bar_5_m:10_l:4%` gives `&a\|\|&c\|\|`; `%progress_bar_50_c:#_p:>_r:-_l:10_cc:&6_pc:&e_rc:&7%` gives `&6#####&7-----` |
| `%progress_bar_<value>_cc:<codes>_pc:<codes>_rc:<codes>_fullbar:<text>%` | `cc:` `pc:` `rc:` colour codes for the three parts (empty means none), `fullbar:` text shown instead of a full bar | Bar with these colours, or the `fullbar` text at 100% or more | as above | `%progress_bar_100_fullbar:Done!%` gives `Done!`; `%progress_bar_50_cc:%` gives `\|\|\|\|\|&c\|\|\|\|\|` |
| `%progress_<current>_<max>_<length>_<fill>_<empty>%` | Positional shorthand; `length`, `fill` (used for completed and progress cells) and `empty` are optional from the right | A bar | Bad number: unresolved | `%progress_3_10%` gives `&a\|\|\|&c\|\|\|\|\|\|\|`; `%progress_3_10_5_#_-%` gives `&a#&e#&c---` |
| `%progress_percent_<value>[_m:<max>]%` | A number, optional maximum | Rounded percent, not clamped | Not a number or a maximum of 0 or less: unresolved | `%progress_percent_45%` gives `45`; `...percent_45_m:90%` gives `50`; `...percent_150%` gives `150` |
| `%progress_percentage_<value>[_m:<max>]%` | as above | The percent with `%` | as above | `%progress_percentage_45%` gives `45%`; `...percentage_1_m:3%` gives `33%` |
| `%progress_fraction_<value>[_m:<max>]%` | as above | `value / max`, up to 4 decimals, zeros trimmed | Maximum 0: unresolved | `%progress_fraction_45%` gives `0.45`; `...fraction_1_m:3%` gives `0.3333` |

Note: because `|` and `%` make poor characters in a table, the progress outputs above use `\|` for the
vertical bar; the real answer is a plain `|`.

## changeoutput

If-then-else on a comparison. 2 placeholders (the second adds `matcherror`).

`%changeoutput_<options>_input:<input>_matcher:<matcher>_ifmatch:<text>_else:<text>%`
`%changeoutput_<options>_input:<input>_matcher:<matcher>_ifmatch:<text>_else:<text>_matcherror:<text>%`

| Part | Meaning |
|---|---|
| Keys | `input`, `matcher`, `ifmatch`, `else`, `matcherror`, in any order, each at most once. A value runs to the next `_<key>:` marker, so values may contain `_` and `:` but not those marker texts. `%changeoutput_equals_input:a_matcher:a_ifmatch:a_b_c_else:n%` gives `a_b_c` |
| Required | `input` and `matcher`. A missing `ifmatch` or `else` is the empty text (an empty answer, not unresolved) |
| Options | Before the first key, joined by `_`: one comparison of `equals` (default), `!equals` (alias `notequals`), `contains`, `!contains`, `startswith`, `endswith`, `>=`, `>`, `<=`, `<`, `ranged`; plus the flags `ignorecase` and `ignorecolor` (strips `&` and `§` codes from both sides) |
| Numeric comparisons | Need numbers on both sides. `ranged` takes `<min>..<max>` inclusive, either side optional (`..10`, `5..`); a reversed range such as `10..1` never matches |
| Not a number | The `matcherror` text is answered when given (it may be empty), otherwise the placeholder stays unresolved |
| Failure | `regex` / `matches`, unknown or repeated options, a repeated key, a missing `input` or `matcher`: unresolved. There is no regular expression engine |

Examples (all computed):

| Placeholder | Result |
|---|---|
| `%changeoutput_>=_input:12_matcher:10_ifmatch:&aReady_else:&cLocked%` | `&aReady` |
| `%changeoutput_equals_input:a_matcher:a_ifmatch:yes_else:no%` | `yes` |
| `%changeoutput_input:a_matcher:a_ifmatch:y_else:n%` (default comparison) | `y` |
| `%changeoutput_contains_ignorecase_input:Hello_matcher:ell_ifmatch:y_else:n%` | `y` |
| `%changeoutput_ranged_input:7_matcher:5..10_ifmatch:in_else:out%` | `in` |
| `%changeoutput_ranged_input:7_matcher:..5_ifmatch:in_else:out%` | `out` |
| `%changeoutput_>_input:abc_matcher:1_ifmatch:a_else:b_matcherror:bad%` | `bad` |
| `%changeoutput_>_input:abc_matcher:1_ifmatch:a_else:b%` | unresolved |
| `%changeoutput_!equals_ignorecolor_input:&aHi_matcher:Hi_ifmatch:same_else:diff%` | `diff` (the colour code is stripped, both sides are `Hi`, so `!equals` fails) |
| `%changeoutput_equals_input:a_matcher:b_ifmatch:y%` | an empty answer (no `else`) |
| `%changeoutput_equals_input:{player_name}_matcher:Steve_ifmatch:me_else:other%` | `me` for Steve |
| `%changeoutput_regex_input:a_matcher:a_ifmatch:y_else:n%` | unresolved |

## random

Random numbers and choices. 4 placeholders. xorshift64* seeded from the clock and process id. Not for security.
Examples with random output cannot be exact; the table gives the range.

| Placeholder | Parameters | Returns | Failure | Example |
|---|---|---|---|---|
| `%random_<min>_<max>%` | Two whole numbers (full `i64` range) | An integer from `min` to `max` inclusive; swapped if reversed | Not two whole numbers: it is tried as an item list, then unresolved | `%random_5_5%` gives `5`; `%random_7_3%` gives `3` to `7` |
| `%random_<a>,<b>,<c>%` | Items separated by `,`; items may be empty and may contain `_`. Tried only if the text is not `<int>_<int>`. At least one comma is needed | One item | No comma: unresolved | `%random_a,b,c%` gives `a`, `b` or `c`; `{random_a_b,c}` gives `a_b` or `c` |
| `%random_decimal_<min>_<max>[_<decimals>]%` | Two numbers, decimals 0 to 10 (default 2) | A decimal between them | Decimals above 10, wrong part count: unresolved | `%random_decimal_1_1%` gives `1.00`; `...decimal_1_1_3%` gives `1.000`; `...decimal_1_1_0%` gives `1` |
| `%random_chance_<percent>%` | A number | The yes/no word, yes with that probability (`>= 100` always, `<= 0` never) | Not a number: unresolved | `%random_chance_100%` gives `yes`; `%random_chance_0%` gives `no` |
