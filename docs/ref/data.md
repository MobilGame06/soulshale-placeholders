# Data expansions: `custom`, `parseother`, `playerlist`, `rel`

All four work without any other plugin. They read the snapshot of online players and ask other namespaces
through the registry, so anything that resolves (`player`, `server`, `perms`, `luckperms`, `groups`, ...) can be
used inside them. Code: `src/expansions/data/`. Author `Soulshale`, version `0.1.0` (the crate version). The
index of all namespaces is [PLACEHOLDERS.md](../PLACEHOLDERS.md).

Placeholders listed by `/papi info`: `custom` depends on your config (0 with the default config),
`parseother` 3, `playerlist` 4, `rel` 9.

How to read "Needs" and "Age": `player` means an online player must be given; `players` means two. Age
`snapshot` means the player data (name, ping, world, position, game mode, op level, join time) is copied by the
refresh task and can be up to `snapshot.refresh_ticks` ticks old (20 ticks = 1 second by default); `live` means
computed on every request. "Unresolved" means the text stays as written.

## `custom`: placeholders from the config

Needs: none by itself (the text you configure may use player placeholders, which then need a player).
Not persistent: rebuilt on `/papi reload`.

Each `[[custom.placeholder]]` entry in `config.toml` becomes `%custom_<id>%`. One expansion answers all of them
(PlaceholderAPI's Javascript expansion does the same with `%javascript_<id>%`). Entries are checked once when
loaded: a bad entry is skipped with a warning (in the log and in the answer of `/papi reload`), and the plugin
and the other entries keep working.

### What `/papi info custom` lists

The list is built from your entries, so it is empty with the default config:

| Kind of entry | Listed placeholders |
|---|---|
| `static`, `format`, `conditional`, `map` with an `input` | `%custom_<id>%` |
| `list`, `animation` | `%custom_<id>%`, `%custom_<id>_<n>%`, `%custom_<id>_count%` |
| `map` without `input` | `%custom_<id>_<input>%` |

Accepted but not listed: `%custom_<id>_size%` (same as `_count`), `%custom_<id>_random%` (list), `%custom_<id>_frame%`
(animation).

### Keys common to all kinds

| Key | Type | Default | Meaning |
|---|---|---|---|
| `id` | text | required | 1 to 48 of `a-z 0-9 . -`, no `_` (it separates the id from its argument). Letters are lower-cased. A duplicate id keeps the first entry |
| `type` | text | `static` | `static`, `format`, `list`, `animation`, `conditional` or `map` (any letter case) |
| `colors` | boolean | `true` for `format`, else `false` | Turn `&` codes in the answer into colours |
| `description` | text | none | Accepted and ignored (for your own notes) |

Any other key that the kind does not use is reported in the log and ignored.

Limits: 512 entries, 4096 characters per text, 256 values / frames / cases / rules per entry, 16 comparisons per
`all` / `any`. Everything above is rejected at load (the entry is skipped).

Every text (`value`, frames, `then`, `else`, ...) may hold nested placeholders (`%x_y%` and `{x_y}`); they are
resolved when asked, one level deeper. A placeholder that refers to itself (directly or through others) stops at
`general.max_depth` and leaves the inner token as written. One top-level placeholder evaluates at most 2000
custom placeholders in total; the rest stay as written. Use `\%`, `\{`, `\}` for literal characters. A scalar
(number, boolean) is accepted where text is expected.

### Keys per kind

| `type` | Keys | Placeholders |
|---|---|---|
| `static` | `value` (required, text) | `%custom_<id>%`; an argument (`%custom_<id>_x%`) is unresolved |
| `format` | `template` (or `value`; required) | `%custom_<id>%` |
| `list` | `values` (required, 1 to 256 texts); `mode` = `cycle` (default), `random` or `index`; `interval_ms` or `interval_ticks` (cycle mode); `index` (index mode: text that resolves to the 1-based position, default `1`) | `%custom_<id>%`, `%custom_<id>_<n>%` (1-based, an empty answer past the end), `%custom_<id>_count%`, `%custom_<id>_random%` |
| `animation` | `frames` (required, 1 to 256 texts); `mode` = `loop` (default) or `pingpong` (also `cycle`, `bounce`, `ping-pong`); `interval_ms` or `interval_ticks` | `%custom_<id>%`, `%custom_<id>_<n>%`, `%custom_<id>_count%`, `%custom_<id>_frame%` (the current frame number, 1-based) |
| `conditional` | `rules` (required, array of tables, 1 to 256); `else` (alias `default`) | `%custom_<id>%`; no rule holds and no `else` gives an empty answer |
| `map` | `cases` (required, table; alias `map`), `input` (text), `default` (text), `ignore_case` (boolean, default `true`) | `%custom_<id>%` when `input` is set; without `input`: `%custom_<id>_<input>%` |

Intervals: `interval_ms` is 50 to 3,600,000 ms; `interval_ticks` is the same range in ticks of 50 ms (1 to 72000).
Giving both is an error. With neither the interval is 1000 ms. The frame follows the wall clock, so every player
sees the same frame and a reload does not restart it.

A `list` or `animation` argument: `%custom_<id>_<n>%` needs a whole number; a fraction is unresolved, `0` or a
number past the end gives an empty answer. In `random` mode, `%custom_<id>%` picks a random value on every
request.

### Conditions

A rule has `then` and exactly one of `if = "<left> <op> <right>"`, `all = [..]` (every condition holds),
`any = [..]` (one of them holds). The first rule that holds wins. Operators (white space around them is
required): `==` `!=` `>` `>=` `<` `<=` `contains` `startswith` `endswith` (words in any letter case). Both sides
are resolved first and trimmed; write a side in `"quotes"` to keep spaces or to compare with an empty text; an
operator inside quotes is text (`"a == b" == c`). When both sides are numbers they are compared as numbers
(`10 > 9`, `1.0 == 1`), otherwise `==` and `!=` compare text exactly and the ordering operators are false;
`contains`, `startswith` and `endswith` are case sensitive. A condition without an operator is a boolean
(`true false yes no on off 1 0`); a leading `!` negates the condition. A typo such as `{x} = 3` is rejected at
load, not silently read as a boolean.

`map` compares the resolved `input` (trimmed) with each key of `cases`; `ignore_case` uses Unicode lower
casing. Two keys that differ only in case warn and keep the first.

### One complete example per kind

Every example is run through the real parsing code by the `doc_examples` unit tests
(`src/expansions/data/doc_examples.rs`). The players are Steve (ping 40, game mode `creative`) and Alex (ping 90,
`survival`).

**static**

```toml
[[custom.placeholder]]
id = "motto"
type = "static"
value = "Play fair"
```

`%custom_motto%` gives `Play fair`. A static text may use nested placeholders:
`value = "Welcome, {player_name}! Your ping is %player_ping% ms."` gives `Welcome, Steve! Your ping is 40 ms.`.

**format** (colours are translated: the text carries `§` codes, shown as colours)

```toml
[[custom.placeholder]]
id = "banner"
type = "format"
template = "&6[&e{player_name}&6] &7online: &f{server_online}"
```

`%custom_banner%` gives, for Steve with 2 players online, the text `[Steve] online: 2` in gold, yellow and grey.
With `colors = false` the `&` codes would stay as written.

**list** (cycles every five seconds; `_2` is the second value)

```toml
[[custom.placeholder]]
id = "tips"
type = "list"
mode = "cycle"
values = ["Use /home", "Vote for rewards", "Be kind"]
interval_ms = 5000
```

`%custom_tips_1%` gives `Use /home`, `%custom_tips_2%` gives `Vote for rewards`, `%custom_tips_3%` gives
`Be kind`, `%custom_tips_4%` an empty answer, `%custom_tips_count%` gives `3`, `%custom_tips%` is the current tip
(one of the three, changing every 5 s), `%custom_tips_random%` a random one. The `index` mode:

```toml
[[custom.placeholder]]
id = "medal"
type = "list"
mode = "index"
index = "{player_level}"
values = ["Bronze", "Silver", "Gold", "Platinum", "Diamond"]
```

If the player's level (from your own placeholder) is 4, `%custom_medal%` gives `Platinum`; a level past the end
gives an empty answer.

**conditional** (first matching rule wins)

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

`%custom_rank%` gives `Fast` for Steve (ping 40), `Okay` for Alex (ping 90, name starts with `A`), and
`Newcomer` when no player is given (the player placeholders do not resolve, so no rule holds). A rule may also use
`any = [...]` or a negation: `if = "!{player_gamemode} == survival"`.

**map** (maps a value to a text)

```toml
[[custom.placeholder]]
id = "mode"
type = "map"
input = "{player_gamemode}"
default = "Unknown"
[custom.placeholder.cases]
survival = "Surviving"
creative = "Building"
```

`%custom_mode%` gives `Building` for Steve and `Surviving` for Alex. Without `input` the text after the id is
mapped: with `id = "tier"`, `default = "Free"` and cases `gold = "&6Gold"`, `silver = "&7Silver"`,
`%custom_tier_gold%` and `%custom_tier_GOLD%` give `&6Gold` and `%custom_tier_bronze%` gives `Free`.

**animation** (the frame follows the clock; `pingpong` plays forwards and backwards)

```toml
[[custom.placeholder]]
id = "spinner"
type = "animation"
mode = "loop"
frames = ["|", "/", "-", "\\"]
interval_ticks = 5
```

`%custom_spinner%` is the current frame (changes every 250 ms), `%custom_spinner_1%` gives `|`,
`%custom_spinner_4%` gives `\`, `%custom_spinner_count%` gives `4`, `%custom_spinner_frame%` gives the current
number 1 to 4. With `mode = "pingpong"` and 3 frames the order is 1, 2, 3, 2, 1, 2, ...

## `parseother`: another player's value

Needs: none (the target is named inside). Age: whatever the inner placeholder has. 3 placeholders.

`<player>` is an online player's name (case ignored) or UUID (hyphenated or 32 hex digits, any case);
`<placeholder>` is written without `%`.

| Placeholder | Returns | Missing / unknown | Example |
|---|---|---|---|
| `%parseother_<player>_<placeholder>%` | The inner placeholder resolved for that player | An unknown or offline player, an unknown inner placeholder, or input over 1024 bytes: unresolved | `%parseother_Steve_player_ping%` gives `40` (when Steve's ping is 40) |
| `%parseother_<uuid>_<placeholder>%` | The same, the player given by UUID | as above; a UUID with a bad digit or length is unresolved | `%parseother_00000000-0000-0000-0000-000000000001_player_name%` gives `Steve` |
| `%parseother_unsafe_<player>_<placeholder>%` | The same. The `unsafe_` prefix is accepted for PlaceholderAPI compatibility; nesting is always on, so it needs no special meaning | as above | `%parseother_unsafe_{player_name}_player_ping%` gives the asking player's ping |

* PlaceholderAPI writes `%parseother_{Steve}_{player_ping}%` in its docs. Here a `{...}` inside a placeholder is
  a nested placeholder that the engine resolves first for the player who asked, so write the inner placeholder
  plainly (`%parseother_Steve_player_ping%`), or with escaped braces (`\{player_ping\}`). Both give the same
  answer. `%parseother_Steve_{player_ping}%` is NOT the same: `{player_ping}` becomes the asking player's ping
  first, and the result is not a placeholder, so the text stays.
* Names may contain `_`: every `_` is tried as the split between player and placeholder, left to right; the
  first online player whose placeholder resolves wins. `%parseother_Alex_player_name_ping%` is unresolved.
* The target can itself be a nested placeholder: `%parseother_{player_name}_player_ping%` is the asking player's
  own ping.
* `parseother` inside `parseother` works up to `general.max_depth`.

## `playerlist`: online players

Needs: no player for `list`, `amount` and `has` with most types; `others` without a player counts everybody;
`nearby:<radius>` and the `distance` sort need the asking player. Age: `snapshot`. 4 placeholders.

Fields are separated by `,` (a placeholder cannot hold white space and `_` ends the namespace). Empty fields
take their default. All words are case-insensitive. Total length is at most 1024 bytes.

| Placeholder | Fields | Returns | Missing / unknown | Example (asked by Steve; players Steve, Alex, bob, Zed, Äpfel) |
|---|---|---|---|---|
| `%playerlist_list,<type>,<separator>,<limit>,<sort>%` | `type` default `online`, `separator` default `, `, `limit` default 500, `sort` default `name` | The names joined by the separator, in the sort order, at most `limit` | An unknown type or sort, a bad limit or a separator over 64 bytes: unresolved. A limit of 0 gives an empty answer | `%playerlist_list%` gives `Alex, bob, Steve, Zed, Äpfel`; `%playerlist_list,others%` gives `Alex, bob, Zed, Äpfel` |
| `%playerlist_amount,<type>%` (alias `count`) | `type` | How many | An unknown type: unresolved | `%playerlist_amount,nonop%` gives `4`; `%playerlist_count%` gives `5` |
| `%playerlist_entry,<type>,<n>,<sort>%` (alias `get`) | `n` from 1 | The n-th name; an empty answer past the end | `n` that is 0, negative or not a number, or an unknown type or sort: unresolved | `%playerlist_entry,online,1%` gives `Alex`; `%playerlist_get,online,5%` gives `Äpfel`; `...entry,online,1,name:desc%` gives `Äpfel`; `...entry,online,6%` gives an empty answer |
| `%playerlist_has,<type>,<name>%` | `name`, compared ignoring case | The yes/no word: the name is in the list | An empty name or an unknown type: unresolved | `%playerlist_has,online,STEVE%` gives `yes`; `%playerlist_has,world:world_nether,steve%` gives `no` |

`<type>`:

| Type | Players |
|---|---|
| `online` (also empty or `all`) | everybody |
| `others` | everybody except the player asking (everybody for console text) |
| `world:<name>` | in that world (case ignored); `world:` without a name is unresolved |
| `dimension:<key>` | in that dimension, for example `dimension:minecraft:the_nether` |
| `gamemode:<name>` | in that game mode (`survival`, `creative`, `adventure`, `spectator`) |
| `op` / `nonop` | operators / everyone else |
| `alive` | players that are alive |
| `nearby:<radius>` | in the same world as the player asking, within the radius in blocks (0 or more), not that player. Without a player or a bad radius: unresolved |

`<sort>`: `name` (default), `ping`, `joined`, `distance` (from the player asking), each with an optional
`:desc` or `:asc` (`name:desc`). Ties fall back to the name (case ignored), then the exact name, then the UUID, so
the order is stable.

`<separator>`: default `, `; `\s` space, `\c` comma, `\n` new line, `\t` tab, `\\` backslash; at most 64 bytes.
`<limit>`: 0 to 500 (larger values are capped to 500).

More verified results (same players): `%playerlist_list,online,\c%` gives `Alex,bob,Steve,Zed,Äpfel`;
`%playerlist_list,,\s|\s,3,name:desc%` gives `Äpfel | Zed | Steve`; `%playerlist_list,online,;,10,ping%` gives
`Zed;Äpfel;bob;Steve;Alex` (pings 0, 0, 10, 40, 90); `%playerlist_list,op%` gives `bob`;
`%playerlist_list,world:world_nether%` gives `Zed`; `%playerlist_list,gamemode:creative%` gives `bob`;
`%playerlist_list,nearby:5%` gives `Alex, Äpfel`.

## `rel`: two players

Needs: two online players (`players`). Age: `snapshot`. 9 placeholders.

`%rel_...%` needs two players: `/papi parserel <a> <b> <text>` and `api::parse_relational(a, b, text)` set both
(`Context::player` and `Context::other`). The built-ins need both players online in the snapshot, else the text
stays as written. `rel` and `other` are reserved names.

| Placeholder | Returns | Missing / unknown | Example |
|---|---|---|---|
| `%rel_distance%` | Distance in blocks with `format.number_decimals` places; `-1` across worlds | Unresolved without two online players | `5.00`; across worlds `-1` |
| `%rel_distance_<decimals>%` | The same with 0 to 10 decimals | A value above 10 or not a number: unresolved | `%rel_distance_3%` gives `5.000` |
| `%rel_distance_blocks%` | The distance rounded down; `-1` across worlds | as `%rel_distance%` | `5` |
| `%rel_same_world%` | The yes/no word | as `%rel_distance%` | `yes` |
| `%rel_same_dimension%` | The yes/no word | as `%rel_distance%` | `no` |
| `%rel_same_gamemode%` (alias `%rel_gamemode_same%`) | The yes/no word | as `%rel_distance%` | `no` |
| `%rel_ping_diff%` | First player's ping minus the second's | as `%rel_distance%` | `-50` (Steve 40, Alex 90) |
| `%rel_<namespace>_<params>%` | `%<namespace>_<params>%` resolved with both players | Unresolved when the namespace does not answer, or for `rel` itself | `%rel_player_name%` gives `Steve` (the first player) |
| `%rel_other_<namespace>_<params>%` | The same with the two players swapped | as above | `%rel_other_player_name%` gives `Alex` |

There is no second trait for relational expansions (PlaceholderAPI's `Relational`): any expansion answers
relationally by reading `Context::other`; expansions that ignore it answer for the first player, so
`%rel_player_name%` is the viewer and `%rel_other_player_name%` the second player. Built-in names win over a
namespace of the same name.
