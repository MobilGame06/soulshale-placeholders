# Soulshale Placeholders compared with PlaceholderAPI

A feature-by-feature comparison with PlaceholderAPI (PAPI) for Paper/Spigot. Soulshale Placeholders is a new
implementation for Soulshale, not a port: it follows PAPI's structure and names where that is possible, so
text written for PAPI keeps working in most cases, and it says plainly where it does not.

Sources: the PAPI side comes from the research in [docs/research/01-placeholderapi.md](research/01-placeholderapi.md)
(PAPI master source and wiki, research date 2026-12-22). The research marks the return values of nearly all
expansion placeholders as UNVERIFIED, so "works the same" claims about values below are limited to what is
stated. The Soulshale side comes from this repository's code and the reference pages in `docs/ref/`.

## Status words

| Status | Meaning |
|---|---|
| Implemented | Works as in PAPI (as far as PAPI's behaviour is verified) |
| Implemented differently | The feature exists; the row says how it differs |
| Not possible on Soulshale | The Soulshale SDK or the plugin model offers no way to do it today; the row says why |
| Not planned | Possible, but not done and not on the plan; the row says why |

## Core: syntax and engine

| Feature | PlaceholderAPI | Soulshale Placeholders | Status |
|---|---|---|---|
| `%identifier_params%` | Split at the first `_`, identifier lower-cased, params kept | Same | Implemented |
| Spaces inside a placeholder | A space before the first `_` ends the span; spaces after it are allowed | Any white space inside the text between the delimiters makes it not a placeholder. Spaces reach an expansion only through a nested value or `<space>` | Implemented differently (stricter) |
| Unknown identifier or `null` result | Token stays | Same (`None` keeps, `Some("")` replaces with nothing) | Implemented |
| Bracket placeholders `{id_params}` | Only when a plugin calls `setBracketPlaceholders` | Resolved together with `%...%` by `/papi parse`, the text API and the host call; nested braces are balanced | Implemented differently |
| Nested placeholders | Not supported (first `%` ends the span) | `%math_{player_ping}*2%`; inner `{}` resolved first, bounded by `general.max_depth`, and a loop ends at the limit | Implemented (an addition) |
| Escapes | None | `\%`, `\{`, `\}` | Implemented (an addition) |
| `containsPlaceholders` | True for any text with two `%` | `api::contains` checks for a valid placeholder of either syntax | Implemented differently |
| Relational `%rel_<ns>_<params>%` | Needs an expansion that implements `Relational`; no bracket variant | No separate trait: any expansion answers by reading the second player; `%rel_other_<ns>_<params>%` swaps the players; `rel` has its own built-ins (`distance`, `same_world`, ...) | Implemented differently |
| Return of values | Plain strings; colours are the consumer's job | Plain strings; `&` codes appear only where documented; `/papi parse` translates them when `format.translate_colors` is on | Implemented |
| Consumer API (`setPlaceholders`, list variants) | Static methods plugins link against | Other plugins call the host's `resolve_placeholders` / `resolve_bracket_placeholders` / `placeholder`; this plugin registers each namespace with the host. The crate's `api::parse` family is for this plugin's own code | Implemented differently |
| `isRegistered`, `getRegisteredIdentifiers` | API methods | `/papi list` and `%service_placeholder_providers%` list the namespaces; other plugins use the host's provider listing | Implemented differently |
| Thread model | Main thread, with async caveats | Placeholders are answered on any thread from a snapshot (age up to `snapshot.refresh_ticks`), so values can be slightly old | Implemented differently |

## Expansions API

| Feature | PlaceholderAPI | Soulshale Placeholders | Status |
|---|---|---|---|
| `PlaceholderExpansion` with identifier, author, version | Jar or plugin class | The `Expansion` trait (identifier, author, version, description, persist, placeholders, request). It is internal: expansions are compiled into the plugin | Implemented differently |
| An expansion from another plugin | Other plugin registers an expansion | Other plugin registers a namespace with the host (`services::register_placeholders`); it works for every plugin and inside nested placeholders here | Implemented differently |
| `persist()` | Survives `/papi reload` | Same: persistent expansions survive; config-defined ones (`custom`) are rebuilt | Implemented |
| `getRequiredPlugin` / `canRegister` | Registers only when a plugin is present | Not needed: `groups` and `economy` are always registered and answer only when a provider exists | Implemented differently |
| `Relational` | Interface | See relational above | Implemented differently |
| `Cacheable`, `Taskable`, `Configurable` | Optional interfaces | Not offered (the expansions are internal) | Not planned |
| Per-expansion config under `expansions.<id>` | Yes | Only `[[custom.placeholder]]` and `expansions.disabled` | Not planned |
| Events (`ExpansionRegisterEvent`, ...) | Bukkit events | None | Not planned |
| Expansion metadata for listing | `getPlaceholders()` | `placeholders()` printed by `/papi info` | Implemented |
| Loading expansion jars | `plugins/PlaceholderAPI/expansions/` | Not possible: Soulshale plugins are native libraries packed as `.soul`; there is no jar to load | Not possible on Soulshale |

## `/papi` commands

PAPI's root is `placeholderapi` with alias `papi`; here `/papi` with alias `/placeholderapi`. Nodes are
`soulshale-placeholders.<sub>` (PAPI: `placeholderapi.<sub>`). See [ref/commands.md](ref/commands.md).

| PAPI command | Soulshale Placeholders | Status |
|---|---|---|
| `/papi help` | `/papi help [page]`, 8 lines per page, only the lines the sender may use | Implemented |
| `/papi version` (default) | `/papi version`; `/papi` alone shows help | Implemented differently |
| `/papi list` | Lists expansions with version, owner and state, and the namespaces of other plugins; at most 50 lines (PAPI prints identifiers, 10 per line) | Implemented differently |
| `/papi info <expansion>` | Author, version, description, owner, persistent, state and up to 50 placeholders | Implemented |
| `/papi parse <player\|me\|--null> <text>` | Same targets; both syntaxes; result is plain text, with `&` codes rendered when `format.translate_colors` is on; cut at 2000 characters | Implemented |
| `/papi bcparse` | Broadcasts to every online player and logs the result. Has its own node (PAPI shares `parse`) | Implemented |
| `/papi cmdparse` | Would run the parsed text as a command as the sender | Not planned: it turns placeholder values into command input, which is an injection risk; use a command plugin |
| `/papi parserel <p1> <p2> <text>` | Two online players; `me` allowed, `--null` not | Implemented |
| `/papi reload` | Re-reads `config.toml`, rebuilds `custom`, restarts the refresh task, reports warnings. No expansion safety check | Implemented differently |
| `/papi register <jar>` | Registers an expansion jar | Not possible on Soulshale (no jar expansions) |
| `/papi unregister <expansion>` | Removes it from this plugin's registry until the next reload; other plugins' namespaces cannot be removed | Implemented differently |
| `/papi dump` | Prints a debug summary to the sender; nothing is uploaded (PAPI posts to a paste service) | Implemented differently |
| `/papi ecloud status` / `list` / `info` / `placeholders` / `download` / `update` / `refresh` / `clear` | Does not exist | Not possible on Soulshale (see eCloud) |
| `/papi ecloud enable` / `disable` (wiki only) | Replaced by the top-level `/papi enable <expansion>` and `/papi disable <expansion>` (until the next reload) | Implemented differently |
| (none) | `/papi debug [on\|off]` | An addition |

## Configuration

| PAPI `config.yml` | Soulshale Placeholders `config.toml` | Status |
|---|---|---|
| `check_updates` | No update checker | Not planned |
| `cloud_enabled`, `cloud_sorting` | No eCloud | Not possible on Soulshale |
| `boolean.true`, `boolean.false` | `format.true_text`, `format.false_text` (default `yes`, `no`) | Implemented |
| `date_format` (default `MM/dd/yy HH:mm:ss`) | `format.date_format` (default `yyyy-MM-dd HH:mm:ss`; tokens `yyyy yy MMM MM M dd d EEE HH H mm ss SSS`) | Implemented differently |
| `detect_malicious_expansions` | Not needed: no external expansions | Not possible on Soulshale |
| `use_adventure_provided_replacer` | Not applicable | Not planned |
| `debug` | `general.debug`, also `/papi debug` | Implemented |
| `expansions.<id>` | Not offered | Not planned |
| (none) | `general.language`, `general.max_depth`, `general.max_output_chars`, `format.utc_offset_minutes`, `format.number_decimals`, `format.translate_colors`, `snapshot.refresh_ticks`, `snapshot.world_names`, `expansions.disabled`, `[[custom.placeholder]]` | Additions |

## eCloud

| Feature | Status |
|---|---|
| Downloading, updating and listing expansions from the eCloud | Not possible on Soulshale: there is no store and no downloadable expansion format; a Soulshale plugin is a native library. Expansions are built in or defined in the config |
| Paper plugins' PlaceholderAPI expansions | They reach native plugins through the host when the Open Bukkit Layer is in use (not part of this plugin) |

## Well-known expansions

Counts are the placeholders this plugin lists, see [PLACEHOLDERS.md](PLACEHOLDERS.md). "PAPI placeholders" are the
names from the research (their return values are unverified).

| PAPI expansion | Soulshale Placeholders | Status |
|---|---|---|
| Player (`player_*`, more than 100 names) | `player`, 79 placeholders: name, display name, tab list name, UUID, handshake host, online, ping, ping of another player, colored ping, game mode, world, dimension, coordinates, yaw, pitch, direction, op, alive, locale, first and last played, session, world time, health, max health, food, saturation, XP and level, air, fire ticks, flying, sneaking, sprinting, held item, configured statistics and play time (read by a task on the player's owner). Not available: sleeping, armor, potion effects, biome, light level, bed, compass, IP, whitelist, ban, `has_permission`, `custom_name`. `has_permission` is answered by the permissions plugin's `perms_has_<node>` | Implemented differently (a subset); the rest is not possible on Soulshale today |
| Server (`server_*`) | `server`, 44 placeholders: online, online per world, max players, TPS, colored TPS, MSPT, colored MSPT, TPS over one and five minutes, MSPT mean, median, p95, min and max over one and five minutes, memory used and limit (bytes, formatted, percent), CPU cores used and available (and percent), tick, tick rate, uptime, started, time patterns, MOTD (with and without colour codes), version, game version, software name and version. Not available: `unique_joins`, `ram_*` (named `memory_*` here), `tps_15` (the longest window is five minutes; `tps_1m` and `tps_5m` exist), `has_whitelist`, chunk and entity counts, `countdown_...` | Implemented differently (a subset); the rest is not possible on Soulshale today |
| World (`world_*`) | `world`, 31 placeholders: name, total, list, exists, loaded, time, ticks, 12 and 24 hour clock, players, weather, raining, thunder, environment, dimension, day and night; `*name*` protects `_`, `$` is the local world. Not available: `biome`, `nearbyEntities`, `seed`, `sealevel`, `canpvp`, `animalallowed`, `monsterallowed`, `difficulty`, `haspermission`, `playerexist`, `isgamerule`, `recentjoin`, `recentquit`, `totalbalance`, `players_<group>_<world>` | Implemented differently (a subset, with additions); the rest is not possible on Soulshale today |
| Math | `math`, 3 forms: expression, `<precision>_`, `<precision>:<mode>_`. Own evaluator (no script engine) with functions and constants | Implemented differently (the exact PAPI output format is unverified) |
| Formatter | `formatter`, 20 forms: `number_format`, `number_from:..._to:...`, `number_round`, `number_shorten`, `number_time`, `text_capitalize`, `text_length`, `text_lowercase`, `text_uppercase`, `text_replace`, `text_substring`; additions `time`, `clock`, `roman`, `ordinal`, `text_title`. Locale handling covers a fixed list of languages and a subset of Java's `DecimalFormat` | Implemented (outputs unverified against PAPI) |
| ParseOther | `parseother`, 3 forms. `{...}` in the docs of PAPI is a nested placeholder here, so write `%parseother_Steve_player_ping%`; the `unsafe_` variant is accepted | Implemented differently |
| PlayerList | `playerlist`, 4 forms, written `%playerlist_list,<type>,<separator>,<limit>,<sort>%` with built-in types (`online`, `others`, `world:`, `gamemode:`, `op`, `nearby:`, ...). PAPI's named, configurable lists (`playerlist_<listName>_<list\|amount\|#>`) do not exist | Implemented differently (not syntax compatible) |
| ChangeOutput | `changeoutput`, same key syntax (`input:`, `matcher:`, `ifmatch:`, `else:`), options `equals`, `contains`, `startswith`, `endswith`, `>=`, `>`, `<=`, `<`, `ranged`, `ignorecase`, `ignorecolor`, plus `matcherror:`. No regular expressions | Implemented differently (no regex) |
| Progress | `progress`: `bar_<value>` with `c:`, `p:`, `r:`, `l:`, `m:`, `fullbar:` (as in PAPI) plus `cc:`, `pc:`, `rc:`, a positional form, `percent`, `percentage`, `fraction` | Implemented (with additions; defaults of PAPI unverified) |
| Statistic (`statistic_*`) | None | Not possible on Soulshale: the SDK gives no read of player statistics |
| Javascript (`javascript_<id>`) | None. The `custom` expansion (`static`, `format`, `list`, `animation`, `conditional`, `map`) covers common uses without code, but cannot run scripts | Not planned (no scripting engine, by design: no code execution from config) |
| Vault (`vault_*`) | No `vault` namespace. `economy` (balance forms, currency, account, name; 14 placeholders) and `groups` (primary group, prefix, suffix, meta, group lists; 12 placeholders) answer from the host's Economy and Groups contracts when a provider exists. The PAPI Vault names are not reproduced | Implemented differently |
| LuckPerms (`luckperms_*`) | Not in this plugin: implemented by `soulshale-perms` under the namespace `perms` with the same placeholder names (28 forms and 3 aliases), registered with the host; they work here and inside nested placeholders. See [PLACEHOLDERS.md](PLACEHOLDERS.md). `groups` reads the same data through the groups contract | Implemented differently (by another plugin) |
| CheckItem | None | Not possible on Soulshale: the SDK gives no cross-thread read of inventories |
| Pinger | None | Not planned: this plugin does no network access |
| Animations (tag-based text animation) | None. `custom` has `animation` and `list` kinds with time-driven frames and `pingpong`; there are no tags or modifiers | Implemented differently (frames only) |
| Essentials and other plugin-specific expansions | None | Not planned (they belong to those plugins, which can register their own namespace with the host) |
| `rng`, `string`, `datetimeformat` (eCloud) | `random`, `string` and `time` exist under their own forms, documented in [ref/util.md](ref/util.md) and [ref/game.md](ref/game.md); compatibility with the eCloud syntaxes was not verified | Implemented differently (unverified) |

## Summary

What is the same: the `%id_params%` syntax, unknown tokens stay, registry and `/papi` commands (`help`,
`version`, `list`, `info`, `parse`, `bcparse`, `parserel`, `reload`, `unregister`, `dump`), relational
placeholders, and the util and data expansions by name.

What is added: nested placeholders, escapes, `{}` syntax in one pass, config-defined placeholders, `ranged` and
`matcherror` in `changeoutput`, `time`, `clock`, `roman`, `ordinal`, `playerlist` types and sorting, services and
diagnostics (`groups`, `economy`, `service`), `/papi enable|disable|debug`.

What is missing, and why: everything that needs data the SDK does not expose across threads (health, inventory,
statistics, biome, chunk and entity counts, TPS averages), eCloud and jar expansions (no such model on
Soulshale), `cmdparse`, scripting, network pings.
