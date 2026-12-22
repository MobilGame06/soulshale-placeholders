# Data expansions: `custom`, `parseother`, `playerlist`, `rel`

All four work without any other plugin. They read the snapshot of online players and ask other
namespaces through the registry, so anything that resolves (`player`, `server`, `perms`,
`luckperms`, ...) can be used inside them.

## `custom`: placeholders from the config

`[[custom.placeholder]]` entries become `%custom_<id>%`. One expansion answers all of them
(PlaceholderAPI's Javascript expansion does the same with `%javascript_<id>%`). It is rebuilt
on `/papi reload`. Entries are checked once when loaded: a bad entry is skipped with a warning
in the log, the plugin and the other entries keep working.

Common keys: `id` (1 to 48 of `a-z 0-9 . -`, no `_`; case is ignored), `type` (default
`static`), `colors` (translate `&` codes in the answer into colours; default true for `format`,
false for the rest). Unknown keys are reported and ignored.

Limits: 512 entries, 4096 characters per text, 256 values / frames / cases / rules per entry, 16
comparisons per `all` / `any`. Everything above is rejected at load.

Every text (`value`, frames, `then`, ...) may hold nested placeholders (`%x_y%` and `{x_y}`);
they are resolved when asked, one level deeper. A placeholder that refers to itself (directly or
through others) stops at `[general] max_depth` and leaves the inner token as written. One top-level placeholder
evaluates at most 2000 custom placeholders in total; the rest stay as written (entries that repeat
each other would otherwise cost 100^depth evaluations). Use `\%`,
`\{`, `\}` for literal characters. A scalar (number, boolean) is accepted where text is expected.

| `type` | Keys | Placeholders |
|---|---|---|
| `static` | `value` | `%custom_<id>%` |
| `format` | `template` (or `value`) | `%custom_<id>%` |
| `list` | `values`, `mode` = `cycle` (default) / `random` / `index`, `interval_ms` or `interval_ticks` (cycle), `index` (index mode: text giving the 1-based position, default `1`) | `%custom_<id>%`, `%custom_<id>_<n>%` (1-based, empty past the end), `%custom_<id>_count%`, `%custom_<id>_random%` |
| `animation` | `frames`, `mode` = `loop` / `pingpong`, `interval_ms` or `interval_ticks` | `%custom_<id>%`, `%custom_<id>_<n>%`, `%custom_<id>_count%`, `%custom_<id>_frame%` (the current number) |
| `conditional` | `rules` (array of tables), `else` (alias `default`) | `%custom_<id>%`; no match and no `else` gives nothing |
| `map` | `input`, `cases` (table; alias `map`), `default`, `ignore_case` (default true) | `%custom_<id>%`; without `input`: `%custom_<id>_<input>%` |

Intervals are 50 to 3,600,000 ms (1 tick = 50 ms); giving both keys is an error. The frame
follows the wall clock, so every player sees the same frame and a reload does not restart it.
The `animation` namespace belongs to the util group; `custom` animations live under `custom`.

### Conditions

A rule has `then` and exactly one of `if = "<left> <op> <right>"`, `all = [..]` (every
condition), `any = [..]` (one of them). The first rule that holds wins. Operators (spaces
around them are required): `==` `!=` `>` `>=` `<` `<=` `contains` `startswith` `endswith`
(words in any letter case). Both sides are resolved first and trimmed; write a side in
`"quotes"` to keep spaces or compare with an empty text; an operator inside quotes is text
(`"a == b" == c`). When both sides are numbers they are
compared as numbers (`10 > 9`, `1.0 == 1`), otherwise `==` and `!=` compare text exactly and the
ordering operators are false; `contains`, `startswith`, `endswith` are case sensitive. A
condition without operator is a boolean (`true false yes no on off 1 0`); a leading `!` negates
a condition. A typo such as `{x} = 3` is rejected at load, not silently read as a boolean.

```toml
[[custom.placeholder]]
id = "rank"
type = "conditional"
else = "Newcomer"
[[custom.placeholder.rules]]
if = "{player_ping} < 50"
then = "Fast"
[[custom.placeholder.rules]]
all = ["{player_ping} < 150", "{player_name} startswith A"]
then = "Okay"
```

`map` compares the resolved `input` (trimmed) with each key of `cases`; `ignore_case` uses
Unicode lower casing. Two keys that differ only in case warn and keep the first.

## `parseother`: another player's value

`%parseother_<player>_<placeholder>%`: `<player>` is an online player's name (case ignored) or
UUID (hyphenated or 32 hex digits, any case); `<placeholder>` is written without `%`:

```
%parseother_Steve_player_ping%
%parseother_00000000-0000-0000-0000-000000000001_player_name%
%parseother_{player_name}_player_ping%        the target is a nested placeholder
```

* PlaceholderAPI writes `%parseother_{Steve}_{player_ping}%` in its docs. Here a `{...}` inside
  a placeholder is a nested placeholder that the engine resolves first for the player who
  asked, so write the inner placeholder plainly, or with escaped braces (`\{player_ping\}`).
  Both give the same answer. PAPI's `unsafe_` variant (target is a placeholder) needs no
  special form because nesting is always on; `%parseother_unsafe_...%` is accepted as an alias.
* Names may contain `_`: every `_` is tried as the split between player and placeholder, left
  to right; the first online player whose placeholder resolves wins.
* Unknown or offline players, unknown placeholders and over-long input (1024 bytes) leave the
  text as written. `parseother` inside `parseother` works up to `[general] max_depth`.

## `playerlist`: online players

Fields are separated by `,` (a placeholder cannot hold white space; `_` ends the namespace).
Empty fields take their default.

| Placeholder | Answer |
|---|---|
| `%playerlist_list,<type>,<separator>,<limit>,<sort>%` | names joined by the separator |
| `%playerlist_amount,<type>%` (also `count`) | how many |
| `%playerlist_entry,<type>,<n>,<sort>%` (also `get`) | the n-th name (from 1), empty past the end |
| `%playerlist_has,<type>,<name>%` | whether the name is in the list (the configured true / false word) |

`<type>`: `online` (default), `others` (not the player asking), `world:<name>`,
`dimension:<key>`, `gamemode:<name>`, `op`, `nonop`, `alive`, `nearby:<radius>` (same world as
the player asking, within the radius, not that player).
`<sort>`: `name` (default), `ping`, `joined`, `distance` (from the player asking), each with an
optional `:desc`. Ties fall back to the name (case ignored), then the UUID: the order is stable.
`<separator>`: default `, `; `\s` space, `\c` comma, `\n` new line, `\t` tab, `\\` backslash;
at most 64 bytes. `<limit>`: 0 to 500 (larger values are capped to 500; no limit means 500).
An unknown type, sort or a bad number leaves the text as written.

## `rel`: two players

`%rel_...%` needs two players: `/papi parserel <a> <b> <text>` and
`api::parse_relational(a, b, text)` set both (`Context::player` and `Context::other`).

| Placeholder | Answer |
|---|---|
| `%rel_distance%`, `%rel_distance_<decimals>%` | distance in blocks (`-1` across worlds); `format.number_decimals` places by default |
| `%rel_distance_blocks%` | the distance rounded down |
| `%rel_same_world%`, `%rel_same_dimension%` | true / false word |
| `%rel_same_gamemode%` (alias `%rel_gamemode_same%`) | true / false word |
| `%rel_ping_diff%` | first player's ping minus the second's |
| `%rel_<namespace>_<params>%` | `%<namespace>_<params>%` resolved with both players |
| `%rel_other_<namespace>_<params>%` | the same with the two players swapped |

The built-ins need both players online in the snapshot, else the text stays. There is no second
trait for relational expansions (PlaceholderAPI's `Relational`): any expansion answers
relationally by reading `Context::other`; expansions that ignore it answer for the first player,
so `%rel_player_name%` is the viewer and `%rel_other_player_name%` the second player. Built-in
names win over a namespace of the same name; `rel` and `other` are reserved.
