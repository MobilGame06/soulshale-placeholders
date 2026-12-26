# Soulshale Placeholders

A PlaceholderAPI-style plugin for a [Soulshale](https://soulshale.org) server. It is a native
Soulshale plugin written in Rust. It adds a registry of expansions, 17 built-in expansions,
nested and relational placeholders, text and number formatting, placeholders you define in the
config, a `/papi` command tree and a text API.

It is optional everywhere: no plugin needs it, and it needs no other plugin.

**Version 1.0.2**, built against Soulshale `0.1.0-beta.40` for Minecraft `26.4.1`. The plugin
needs plugin API `1.0` and Soulshale beta.39 or newer (the version, MOTD, name, handshake host and tick window
placeholders read what beta.38 added to the plugin API, the memory and CPU placeholders what beta.39 added). Tested live on beta.40.

The plugin list entry (name, description, category) is in `soulshale-plugin.toml`; its icon is `assets/icon.png`.

## Documentation

| Page | What is in it |
|---|---|
| [docs/PLACEHOLDERS.md](docs/PLACEHOLDERS.md) | Index of every namespace: the 17 built-in ones with counts and links, the `perms` namespace of `soulshale-perms`, and how to add your own |
| [docs/ref/game.md](docs/ref/game.md) | `player`, `server`, `world`, `time`: every placeholder with syntax, return value, missing behaviour and example |
| [docs/ref/util.md](docs/ref/util.md) | `math`, `formatter`, `string`, `progress`, `changeoutput`, `random` |
| [docs/ref/data.md](docs/ref/data.md) | `custom` (all keys, one tested example per kind), `parseother`, `playerlist`, `rel` |
| [docs/ref/services.md](docs/ref/services.md) | `groups`, `economy`, `service` (optional providers) |
| [docs/ref/commands.md](docs/ref/commands.md) | Every `/papi` subcommand: syntax, permission node, console behaviour, example output, messages |
| [docs/PLACEHOLDERAPI-COMPARISON.md](docs/PLACEHOLDERAPI-COMPARISON.md) | Feature-by-feature comparison with PlaceholderAPI, with an honest status for each feature |
| [CHANGELOG.md](CHANGELOG.md) | What changed |

Sections below: [Installation](#installation), [Quick start](#quick-start), [Configuration](#configuration),
[Commands](#commands-and-permission-nodes), [Expansions](#expansions), [Custom placeholders](#custom-placeholders),
[API for plugin authors](#api-for-plugin-authors).

## Features

- **Two syntaxes.** `%identifier_params%` and `{identifier_params}`. The identifier is
  case-insensitive, the parameters keep their case.
- **17 built-in expansions** in four groups: game (`player`, `server`, `world`, `time`), util
  (`math`, `formatter`, `string`, `progress`, `changeoutput`, `random`), data (`custom`,
  `parseother`, `playerlist`, `rel`) and services (`groups`, `economy`, `service`).
- **Nested placeholders.** `%math_{player_ping}/2%`: the inner placeholder is resolved first.
  Depth and output length are bounded.
- **Relational placeholders.** `%rel_distance%` and `%rel_<namespace>_<params>%` for two players.
- **Config-defined placeholders.** `%custom_<id>%` with the kinds `static`, `format`, `list`,
  `animation`, `conditional` and `map`, no code needed.
- **Host integration.** Every enabled namespace is registered with the Soulshale host, so other
  plugins resolve `%player_name%` and the rest through the host's placeholder service.
- **Optional services.** When a groups or economy provider is installed (for example
  `soulshale-perms`), the `groups` and `economy` expansions answer. Without one they
  stay silent.
- **`/papi` commands** (alias `/placeholderapi`): help, version, list, info, parse, bcparse,
  parserel, reload, enable, disable, unregister, dump, debug. Messages in English and German.
- **Text API** for this plugin's own code (`parse`, `parse_bracket`, `parse_all`,
  `parse_relational`, `contains`).

## Installation

1. Download `soulshale-placeholders-<version>.soul` from the releases and put it as it is into the
   server's `plugins/` folder. Check it against `SHA256SUMS`.
2. Start the server once. The folder `plugins/soulshale-placeholders/` is created with
   `config.toml` (the defaults shown in [Configuration](#configuration)).
3. Operators get every `/papi` node by default. Other players need the nodes granted through a
   permissions plugin (see [Commands and permission nodes](#commands-and-permission-nodes)).

No other plugin is needed. Install a permissions or economy plugin if you want the `groups` and
`economy` expansions to answer.

## Quick start

Try these as an operator or on the console. `/papi parse <player|me|--null> <text>` resolves the
text and prints the result.

1. Your own values:

   ```
   /papi parse me %player_name% is in %player_world% with %player_ping% ms
   ```

2. Nested placeholders (the inner one is resolved first):

   ```
   /papi parse me Double ping: %math_{player_ping}*2%
   ```

3. Server numbers and a formatted value:

   ```
   /papi parse --null %server_online%/%server_max_players% players, TPS %server_tps%
   /papi parse --null %formatter_number_shorten_1234567%
   ```

4. A placeholder defined in `config.toml` (add the entry, then run `/papi reload`):

   ```toml
   [[custom.placeholder]]
   id = "motto"
   type = "static"
   value = "Play fair"
   ```

   ```
   /papi parse --null Rule one: %custom_motto%
   ```

5. Two players (relational) and another player's value:

   ```
   /papi parserel Steve Alex %rel_distance_1% blocks apart
   /papi parse me Alex has %parseother_Alex_player_ping% ms
   ```

Inside other plugins' texts you use the same placeholders; whether a plugin resolves them depends
on that plugin (see [Compatibility](#compatibility-with-placeholderapi) and
[API for plugin authors](#api-for-plugin-authors)).

## Configuration

`plugins/soulshale-placeholders/config.toml`, written with these defaults on the first start.
`/papi reload` re-reads it. Every value is clamped to its range, so a typo cannot break the plugin.

Wrong types and unknown values never stop the plugin: the default is used and a warning is logged (and shown by
`/papi reload`). Numbers outside the range are clamped to it (only `format.utc_offset_minutes` warns about it).

| Key | Type | Default | Range | Meaning |
|---|---|---|---|---|
| `general.debug` | boolean | `false` | | Log what the plugin does (registered namespaces, refreshes, resolve problems). `/papi debug` switches it until the next reload |
| `general.language` | string | `"en"` | `"en"`, `"de"` | Language of command messages when a player's own language is unknown (and for the console). Another value warns and keeps the old one |
| `general.max_depth` | integer | `4` | 1 to 16 | Levels of nested placeholders that are resolved. Deeper ones stay as written. Also stops an expansion that refers to itself |
| `general.max_output_chars` | integer | `65536` | 256 to 1048576 | Longest text one resolve produces, in bytes (the name says characters, the limit counts bytes). Longer output is cut on a character boundary |
| `format.true_text` | string | `"yes"` | any text | What a true value prints as |
| `format.false_text` | string | `"no"` | any text | What a false value prints as |
| `format.date_format` | string | `"yyyy-MM-dd HH:mm:ss"` | tokens below | Date pattern. Tokens: `yyyy yy MMM MM M dd d EEE HH H mm ss SSS`; text in single quotes is literal |
| `format.utc_offset_minutes` | integer | `0` | -720 to 840 | Minutes added to UTC when a date is printed (`120` is UTC+2). Clamped (with a warning) |
| `format.number_decimals` | integer | `2` | 0 to 10 | Fractional digits of numbers (TPS, coordinates, distance, ...) |
| `format.translate_colors` | boolean | `true` | | Turn `&` codes (`&a`, `&#ff8800`) into colours in the text API and `/papi parse` |
| `snapshot.refresh_ticks` | integer | `20` | 1 to 1200 | Ticks between refreshes of the player and server snapshot (20 ticks are one second). Join and quit are applied at once |
| `snapshot.player_refresh_ticks` | integer | `20` | 1 to 1200 | Ticks between reads of one player's health, food, XP, air, flying, held item and statistics. The SDK reads them only on the player's own owner, so one task per player does it |
| `snapshot.statistics` | list of strings | `["minecraft.custom:minecraft.play_time"]` | up to 32 names | Statistics `%player_statistic_<name>%` may answer, written like `minecraft.custom:minecraft.jump` (verified against a live server); the colon spelling `minecraft:custom:minecraft:jump` is converted to it and both collapse into one entry; one that is not listed stays unresolved. The play-time one also feeds `%player_playtime%`. Invalid entries warn and are dropped |
| `snapshot.world_names` | list of strings | not set | | Extra world names to try when a world's name is unknown (`world`, `world_nether` and `world_the_end` are found by themselves, based on `level-name`) |
| `server.version_name` | string | `""` | up to 64 characters, no control characters | Overrides `%server_version%` (not `%server_game_version%`). Empty uses the game version the server reports, and the table of verified protocol numbers if it reports none. An invalid value warns and is ignored |
| `expansions.disabled` | list of strings | `[]` | built-in identifiers | Expansions to switch off, for example `["random"]`. A switched-off expansion answers nothing and its namespace is not registered with the host, so another plugin may provide it |
| `[[custom.placeholder]]` | array of tables | none | up to 512 entries | Your own placeholders, see [Custom placeholders](#custom-placeholders) |

```toml
[general]
debug = false
language = "en"
max_depth = 4
max_output_chars = 65536

[format]
true_text = "yes"
false_text = "no"
date_format = "yyyy-MM-dd HH:mm:ss"
utc_offset_minutes = 0
number_decimals = 2
translate_colors = true

[snapshot]
refresh_ticks = 20
# world_names = ["lobby", "arena"]

[server]
version_name = ""

[expansions]
disabled = []
```

## Commands and permission nodes

`/papi` (alias `/placeholderapi`). The console can run every command. Messages follow the client
language (English or German). A subcommand the sender may not use is hidden: no tab completion,
no usage, no feedback. Every command needs `soulshale-placeholders.command` plus the node of its
subcommand. All nodes default to operators.

| Command | Node | What it does |
|---|---|---|
| `/papi`, `/papi help [page]` | `soulshale-placeholders.command` | Help; lists only the lines the sender may use, 8 per page |
| `/papi version` | `soulshale-placeholders.version` | Version and number of active expansions |
| `/papi list` | `soulshale-placeholders.list` | Namespaces of this plugin (version, owner, state) and of other plugins (from the host's providers); at most 50 lines |
| `/papi info <expansion>` | `soulshale-placeholders.info` | Author, version, description, owner, persistent, state and up to 50 placeholders; for another plugin's namespace, the providing plugin |
| `/papi parse <player\|me\|--null> <text>` | `soulshale-placeholders.parse` | Resolves `%id_params%` and `{id_params}` and shows the result |
| `/papi bcparse <player\|me\|--null> <text>` | `soulshale-placeholders.bcparse` | The same, sent to every online player |
| `/papi parserel <player> <player> <text>` | `soulshale-placeholders.parserel` | Relational parse for two online players; `me` is allowed, `--null` is not |
| `/papi reload` | `soulshale-placeholders.reload` | Re-reads the config, rebuilds config-defined placeholders, reports the count and warnings |
| `/papi enable <expansion>` | `soulshale-placeholders.enable` | Switches an expansion on until the next reload or restart |
| `/papi disable <expansion>` | `soulshale-placeholders.disable` | Switches it off (its namespace leaves the host) until the next reload or restart; use `expansions.disabled` to keep it off |
| `/papi unregister <expansion>` | `soulshale-placeholders.unregister` | Removes an expansion from this plugin's registry until the next reload; other plugins' namespaces cannot be removed |
| `/papi dump` | `soulshale-placeholders.dump` | Prints a debug summary (version, counts, providers, settings) to the sender. Nothing is uploaded |
| `/papi debug [on\|off]` | `soulshale-placeholders.debug` | Toggles debug logging until the next reload |

`soulshale-placeholders.admin` is registered as the name for "everything", but the Soulshale host
does no wildcard expansion. To grant all nodes with `soulshale-placeholders.*` you need a
permissions plugin that expands wildcards (such as `soulshale-perms`); otherwise grant the single
nodes.

Output and safety:

- The text of `parse`, `bcparse` and `parserel` is one greedy argument, so `%`, `{`, `}` and `*`
  are fine. Results are never read as MiniMessage: they are sent as plain text, or with `&` codes
  rendered when `format.translate_colors` is on. Output is cut at 2000 characters.
- Values inside the plugin's own messages (names, descriptions, placeholders) are escaped, so a
  reply cannot contain tags from input.
- `me` needs a player. `--null` parses without a player.
- Tab completion offers subcommands the sender may use, expansion identifiers, player names and,
  for `parse`, `%<id>_` prefixes (`{<id>_` for `bcparse`), at most 100 entries.
- `register` and `ecloud` of PlaceholderAPI do not exist: expansions are built in or defined in
  the config.

## Expansions

17 built-in expansions with 282 listed placeholders (plus your own `custom` entries). The index of all namespaces, including `perms` of `soulshale-perms`, is [docs/PLACEHOLDERS.md](docs/PLACEHOLDERS.md); the full placeholder tables are in the reference pages.

| Group | Expansion | Placeholders | What it answers | Reference |
|---|---|---|---|---|
| game | `player` | 79 | Name, display and tab list name, UUID, handshake host, ping, game mode, world, coordinates, facing, op state, locale, join and session times, health, food, XP, air, held item, statistics, play time | [game](docs/ref/game.md) |
| game | `server` | 44 | Players online, slots, TPS and MSPT (also over the last minute and five minutes), memory and CPU use, tick counter, MOTD, game version, software, uptime, server time | [game](docs/ref/game.md) |
| game | `world` | 31 | World list and per-world time, weather, environment, day or night, player count | [game](docs/ref/game.md) |
| game | `time` | 16 | Current date and time parts, Unix time, custom date patterns | [game](docs/ref/game.md) |
| util | `math` | 3 | Expressions with operators, functions, precision and rounding modes | [util](docs/ref/util.md) |
| util | `formatter` | 20 | Number formats, shortening, durations, clock, roman and ordinal numbers, text case and replace | [util](docs/ref/util.md) |
| util | `string` | 17 | Length, substring, replace, contains, pad, repeat, split and more | [util](docs/ref/util.md) |
| util | `progress` | 7 | Coloured progress bars, percent and fraction | [util](docs/ref/util.md) |
| util | `changeoutput` | 2 | If-then-else on a comparison (equals, contains, numbers, ranges) | [util](docs/ref/util.md) |
| util | `random` | 4 | Random integers, decimals, list items and chance | [util](docs/ref/util.md) |
| data | `custom` | yours | Placeholders defined in `config.toml` | [data](docs/ref/data.md) |
| data | `parseother` | 3 | A placeholder resolved for another online player | [data](docs/ref/data.md) |
| data | `playerlist` | 4 | Lists, counts and entries of online players with filters and sorting | [data](docs/ref/data.md) |
| data | `rel` | 9 | Relational placeholders for two players | [data](docs/ref/data.md) |
| services | `groups` | 12 | Primary group, prefix, suffix, meta and groups from a groups provider | [services](docs/ref/services.md) |
| services | `economy` | 14 | Balance, currency and account from an economy provider | [services](docs/ref/services.md) |
| services | `service` | 17 | Diagnostics: which plugin provides which contract | [services](docs/ref/services.md) |

The commands are documented in [docs/ref/commands.md](docs/ref/commands.md). The comparison with PlaceholderAPI is in
[docs/PLACEHOLDERAPI-COMPARISON.md](docs/PLACEHOLDERAPI-COMPARISON.md).

## Nested placeholders and escapes

The exact rules of the resolver (`src/engine/parse.rs`):

- The head and tail are `%` and `%`, or `{` and `}`. The text between them is split at the first
  `_` into the identifier (lower-cased) and the parameters (case kept). Without `_` it is an
  identifier without parameters (`%player%`).
- An empty identifier or white space inside is not a placeholder: `100% sure %player_name%`
  works. A head without a tail stays as written. A placeholder nobody resolves stays exactly as
  written.
- **Nesting.** Placeholders inside the parameters are resolved first. Inside `%...%` the
  parameters may hold `{...}` placeholders: `%math_{player_level}*2%`. Inside `{...}` they may
  hold `{...}` (balanced braces) and `%...%` ones. `%` inside `%...%` cannot nest, because the
  next `%` ends the placeholder; use `{}` for the inner one.
- Values are never scanned again, so a value that looks like a placeholder stays text.
- **Escapes.** `\%` is a literal `%`, `\{` a literal `{` and `\}` a literal `}`; the backslash is
  dropped. Only the characters of the syntax being resolved are unescaped, so a `%` pass leaves
  `\{` for a later `{}` pass. A backslash before anything else is text.
- **Limits.** Nesting goes at most `general.max_depth` levels deep (default 4); deeper
  placeholders stay as written. This also stops an expansion that refers to itself, even through
  the host. The output is cut at `general.max_output_chars` bytes (default 65536), on a character
  boundary.
- In `/papi parse` and the text API both syntaxes are resolved in one left-to-right pass. When
  the host calls one of our namespaces, nested `{...}` in the parameters are resolved first; the
  outer placeholder syntax is the host's.

## Relational placeholders

`%rel_...%` needs two players: `/papi parserel <a> <b> <text>`, or
`api::parse_relational(a, b, text)` in the plugin's own code. Inside `rel`:

| Placeholder | Answer |
|---|---|
| `%rel_distance%`, `%rel_distance_<decimals>%` | Distance in blocks (`-1` across worlds) |
| `%rel_distance_blocks%` | The distance rounded down |
| `%rel_same_world%`, `%rel_same_dimension%`, `%rel_same_gamemode%` | The configured yes or no word |
| `%rel_ping_diff%` | First player's ping minus the second's |
| `%rel_<namespace>_<params>%` | `%<namespace>_<params>%` resolved with both players |
| `%rel_other_<namespace>_<params>%` | The same with the two players swapped |

There is no separate relational trait: an expansion answers relationally by reading the second
player, and one that ignores it answers for the first player. So `%rel_player_name%` is the first
player and `%rel_other_player_name%` the second. `rel` and `other` are reserved names. The
built-ins need both players online, else the text stays as written. Details in
[docs/ref/data.md](docs/ref/data.md).

## Custom placeholders

`[[custom.placeholder]]` entries in `config.toml` become `%custom_<id>%`, served by one expansion that is rebuilt
on `/papi reload`. An entry is checked once when loaded: a bad entry is skipped with a warning in the log (and in
the answer of `/papi reload`), the plugin and the other entries keep working. Every text may hold nested
placeholders (`%x_y%` and `{x_y}`); use `\%`, `\{`, `\}` for literal characters. The complete key tables, the
condition syntax and the limits are in [docs/ref/data.md](docs/ref/data.md#custom-placeholders-from-the-config).

Keys of every entry:

| Key | Type | Default | Meaning |
|---|---|---|---|
| `id` | string | required | 1 to 48 of `a-z 0-9 . -`, no `_`, case ignored. A duplicate keeps the first entry |
| `type` | string | `"static"` | `static`, `format`, `list`, `animation`, `conditional` or `map` |
| `colors` | boolean | `true` for `format`, else `false` | Turn `&` codes in the answer into colours |

Limits: 512 entries, 4096 characters per text, 256 values, frames, cases or rules per entry, 16 conditions per
`all` / `any`. Intervals are 50 to 3,600,000 ms (`interval_ms`) or the same in ticks of 50 ms
(`interval_ticks`); give one of them, not both; the default is 1000 ms.

Every example below is run through the real parsing code by a unit test (`src/expansions/data/doc_examples.rs`),
with the players Steve (ping 40, game mode `creative`) and Alex (ping 90, `survival`).

**static** (key `value`)

```toml
[[custom.placeholder]]
id = "motto"
type = "static"
value = "Play fair"
```

`%custom_motto%` gives `Play fair`.

**format** (key `template`, or `value`; colours on by default)

```toml
[[custom.placeholder]]
id = "banner"
type = "format"
template = "&6[&e{player_name}&6] &7online: &f{server_online}"
```

`%custom_banner%` gives `[Steve] online: 2` in colours for Steve with two players online.

**list** (keys `values`, `mode` = `cycle` / `random` / `index`, `interval_ms` or `interval_ticks`, `index`)

```toml
[[custom.placeholder]]
id = "tips"
type = "list"
mode = "cycle"
values = ["Use /home", "Vote for rewards", "Be kind"]
interval_ms = 5000
```

`%custom_tips%` is the current tip (changes every 5 seconds), `%custom_tips_2%` gives `Vote for rewards`,
`%custom_tips_count%` gives `3`, `%custom_tips_random%` a random tip.

**conditional** (keys `rules`, `else`; the first matching rule wins)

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

`%custom_rank%` gives `Fast` for Steve and `Okay` for Alex. A rule has `then` and exactly one of `if`, `all`
(every condition) or `any` (one condition). Operators (with spaces around them): `==` `!=` `>` `>=` `<` `<=`
`contains` `startswith` `endswith`; numbers on both sides compare as numbers; a leading `!` negates.

**map** (keys `cases`, `input`, `default`, `ignore_case`)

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

`%custom_mode%` gives `Building` for Steve and `Surviving` for Alex. Without `input`, `%custom_mode_<input>%`
maps the text you pass.

**animation** (keys `frames`, `mode` = `loop` / `pingpong`, `interval_ms` or `interval_ticks`)

```toml
[[custom.placeholder]]
id = "spinner"
type = "animation"
mode = "loop"
frames = ["|", "/", "-", "\\"]
interval_ticks = 5
```

`%custom_spinner%` is the current frame (changes every 250 ms, the same for every player), `%custom_spinner_1%`
gives `|`, `%custom_spinner_count%` gives `4`, `%custom_spinner_frame%` the current number.

## Optional integration

**This plugin works alone.** The `player`, `server`, `world`, `time`, util and data expansions
need nothing else.

**With a permissions or economy plugin** (`soulshale-perms`, or any plugin that provides the
host's groups or economy contract), the `groups` and `economy` expansions answer:
`%groups_prefix%`, `%groups_primary%`, `%economy_balance%` and so on. These
expansions are always registered, so they appear in `/papi list`, but while there is no provider
a placeholder stays as written (for example `%groups_prefix%`) and never prints an error.
Providers may come and go at runtime; the next request picks up the change.

No Vault or other Paper-plugin expansions are shipped. With the Open Bukkit Layer, PlaceholderAPI
expansions of Paper plugins reach native plugins through the host anyway.

**`soulshale-perms` never depends on this plugin.** It registers its own namespace `perms` with the host, and the host resolves `%perms_...%` for whoever
asks, even when this plugin is missing. With this plugin installed, that namespace also works
inside nested placeholders, because unknown namespaces are asked from the host:
`%math_{perms_meta_level}*2%`.

**When this plugin is absent:** every other plugin keeps working. Plugins that call the host's
placeholder service simply get no answer for the namespaces this plugin provided, so
`%player_name%`, `%math_...%`, `%custom_...%` and the rest stay as written, unless another plugin
provides them. Nested `{}` placeholders are gone too, since the host resolves one level and never
rescans. The `/papi` commands are gone with it.

## Compatibility with PlaceholderAPI

The full feature-by-feature table is [docs/PLACEHOLDERAPI-COMPARISON.md](docs/PLACEHOLDERAPI-COMPARISON.md).

This plugin follows the structure and the names of PlaceholderAPI where that is possible, so
text written for it keeps working. It is a new implementation for Soulshale, not a port.

Cloned: the `%identifier_params%` syntax, the expansion registry and `/papi` commands
(`parse`, `bcparse`, `parserel`, `list`, `info`, `reload`, `version`, `enable`, `disable`,
`dump`, `debug`), relational placeholders, `parseother`, `playerlist`, the util group (math,
formatter, string, progress, changeoutput, random), and nested placeholders.
`{}` brackets are supported as in the Soulshale host.

Differences:

- Written in the `parseother` docs of PlaceholderAPI as `%parseother_{Steve}_{player_ping}%`;
  here `{...}` inside a placeholder is a nested placeholder, so write
  `%parseother_Steve_player_ping%` (see [docs/ref/data.md](docs/ref/data.md)).
- Return values of the util expansions follow the documented decisions in the reference pages;
  PlaceholderAPI's exact outputs were not verified one by one.

Not cloned, with the reason:

- **eCloud** (`/papi ecloud`, downloading expansions): Soulshale plugins are native libraries
  packed as `.soul`; there is no store to download from and no jar to load.
- **`/papi register`** and **jar expansions**: the same reason. Expansions are built in or
  defined in the config.
- **`javascript` expansion**: there is no scripting engine. The `custom` expansion (lists,
  conditionals, maps, formats, animations) replaces the common uses.
- **Placeholders that need data the host does not expose across threads**: see
  [Performance and threading](#performance-and-threading).

## API for plugin authors

Other plugins do not link this crate. They reach our placeholders through the Soulshale host,
because every enabled expansion registers its namespace with the host
(`services::register_placeholders`). So any plugin resolves `%player_name%` with the host call
`services::resolve_placeholders` (or `resolve_bracket_placeholders`, or `placeholder` for a single
value), and this plugin answers for its namespaces.

How our nesting layer behaves: when the host calls one of our namespaces, the `{...}`
placeholders in the parameters are resolved first, for the same player, with the same depth limit
(`general.max_depth`). Namespaces this plugin does not hold are asked from the host, so `perms` and namespaces of other plugins work inside nested placeholders. A placeholder nobody
resolves stays as written. Providers can be called from any thread.

A plugin that wants to offer its own namespace registers it with the host; it then works for
every plugin and inside our nested placeholders, with or without this plugin installed:

```rust
use soulshale_plugin::services::{self, ServicePriority};
use soulshale_plugin::Uuid;

// Register `%shop_<params>%`. `None` means "not mine": the text stays as written.
services::register_placeholders("shop", ServicePriority::Normal, |player: Option<Uuid>, params: &str| {
    match params {
        "name" => Some("Soulshale Shop".to_owned()),
        "open" => Some("yes".to_owned()),
        _ => None,
    }
})?;

// Resolve a text for a player. Placeholders nobody resolves stay as they are.
let text = services::resolve_placeholders(Some(player_uuid), "Welcome to %shop_name%!")?;
```

If this plugin is installed, `%math_{player_ping}*2%` and `%shop_name%` inside the same text
resolve together; if it is not, `%shop_name%` still resolves through the host.

The `Expansion` trait of this crate is internal: expansions of this plugin are compiled into it.
A separate plugin registers a namespace through the host as shown above. The crate's own text API
(`api::parse`, `parse_bracket`, `parse_all`, `parse_relational`, `contains`) is for code inside
this plugin.

## Performance and threading

The host may call placeholder providers from any thread and reads no world while doing so.
Therefore values of players and the server come from a snapshot. A task on the global owner copies
the data every `snapshot.refresh_ticks` ticks (default 20, one second); join and quit are applied
at once. A value can therefore be as old as `refresh_ticks`. Lower the number for fresher values at
a small cost.

Health, food, XP, air, flying, held item and statistics can only be read on the player's own owner. One
repeating task per player (started at join, stopped at quit, restarted after a respawn) copies them every
`snapshot.player_refresh_ticks` ticks (default 20); the cost grows with the number of players and the length of
`snapshot.statistics`. Until its first run those placeholders stay as written.

Everything else (math, string, formatter, `custom`, `rel`, `playerlist`) is computed on request
from parameters and the snapshot, without file or network access. A panic inside an expansion is
caught: it answers nothing, and the first time is logged.

**Not available**, because the SDK gives no cross-thread access to it (the full lists are in
[docs/ref/game.md](docs/ref/game.md), section "Not available" of each expansion): health, food,
XP and level, air, flying, sneaking and sprinting, armor and held items, potion effects, biome,
light level, IP address, bans and whitelist, play time and statistics, `has_permission`, the
entity and chunk counts, and TPS averages longer than five minutes (`%server_tps_1m%` and `%server_tps_5m%` exist; `%server_mspt%` is the average over the last 100 ticks). Use the
permissions plugin's own namespace for permission checks.

## Limitations

- Verified so far on a local test server with one fake player: the commands, parsing, nesting and
  the optional integration with `soulshale-perms`. **Not tested** on a real server with several
  players: relational placeholders, `playerlist`, `parseother` across real players, `bcparse` to
  many players, the load of many placeholders per second, and economy providers.
- Unit tests cover the engine, the util expansions and the data expansions.
- Values are up to `snapshot.refresh_ticks` old (health, food, XP, held item and statistics: up to
  `snapshot.player_refresh_ticks`).
- `%server_motd%`, `%server_version%`, `%server_name%`, `%server_software_version%` and
  `%player_displayname%`, `%player_listname%`, `%player_handshake_host%` and the tick window placeholders need Soulshale beta.38 or newer, and the memory and CPU placeholders beta.39 or newer. On an older server (checked on beta.36)
  the plugin does not load at all: the server logs `its load failed`, because the plugin API it is
  built against is missing there. There is no partial mode.
- MOTD and display names are flattened from JSON text components: colours, bold, italic, underline, strikethrough and obfuscation become `&` codes; translated, scoreboard, selector and NBT parts contribute nothing; text is cut at 4096 characters.
- Memory and CPU use (`%server_memory_*%`, `%server_cpu_*%`) come from the host (`server::resources()`) and are unresolved when the platform does not report a figure, when there is no limit (`%server_memory_limit%`, `%server_memory_percent%`) and until the first readings exist. The tick windows are limited to the last five minutes (6000 ticks) and show nothing until that many ticks ran.
- No `%permission_has_<node>%`: the check needs a player handle and
  documents no thread rule.
- The host has no wildcard expansion; see the permission nodes above.

## Troubleshooting

- **A placeholder stays as written.** It is unknown, disabled, needs a player and none is given
  (use `me` or a name instead of `--null`), the player is offline, or it is in the "not available"
  lists. Check with `/papi list`, `/papi info <expansion>` and `/papi parse`.
- **`%groups_...%` or `%economy_...%` stays as written.** No provider is installed. Check
  `%service_groups_available%` and `%service_economy_available%`.
- **A `custom` placeholder is missing.** The log has a warning for the entry that was skipped;
  fix it and run `/papi reload`. Turn on `/papi debug on` for more detail.
- **Nested placeholders do not resolve.** The depth is above `general.max_depth`, or the inner
  placeholder uses `%` inside `%...%`; write the inner one with `{...}`.
- **A `{` or `%` should stay literal.** Escape it with `\{`, `\}` or `\%`.
- **Colours do not show.** `format.translate_colors` is off, or the plugin that receives the text
  does not read `&` codes.
- **A value is old.** Lower `snapshot.refresh_ticks`.
- **Another plugin cannot resolve `%player_name%`.** Check `/papi list` that the namespace is
  registered and not in `expansions.disabled`, and that the other plugin uses the host's
  placeholder service.
- **`/papi dump`** prints a debug summary to the sender for a bug report. Nothing is uploaded.

## Build

Rust `1.99.0` is pinned by `rust-toolchain.toml`. The build fetches the Soulshale SDK from its git
tag, so git access is needed.

```sh
cargo build --release    # target/release/soulshale_placeholders.dll, or libsoulshale_placeholders.so / .dylib
cargo test --locked --release
cargo clippy --locked --release -- -D warnings
cargo fmt --check
```

To pack the `.soul` by hand: it is a zip that holds `plugin.toml` at the top and the library in
`native/<target>/`, for example `native/x86_64-pc-windows-msvc/soulshale_placeholders.dll`. The
release workflow also adds `README.md`, `CHANGELOG.md` and `LICENSE`. For a test server you can
also copy `plugin.toml` and the library into the plugin folder.

## Release

1. Set the same `version` in `plugin.toml` and `Cargo.toml`, and add the release to `CHANGELOG.md`.
2. Push a tag `v<version>`. The tag must match the version in `plugin.toml`.

The workflow (`.github/workflows/release.yml`) runs format, clippy and the tests, builds for Linux
(x86_64 and aarch64, glibc 2.28), Windows (x86_64) and macOS (aarch64 and x86_64), and publishes
`soulshale-placeholders-<version>.soul` with `SHA256SUMS`. Starting it by hand is a dry run.

## License

Apache-2.0, see `LICENSE`.

This is an independent project. It is not affiliated with or endorsed by the PlaceholderAPI or
LuckPerms projects. They are referred to only for their feature sets and placeholder names.
