# PlaceholderAPI (Paper/Spigot) - Feature Inventory for a Rust Clone

Research date: 2026-12-22. Sources: the GitHub repository `PlaceholderAPI/PlaceholderAPI` (master branch source files fetched raw), the official wiki `https://wiki.placeholderapi.com/`, the eCloud listing `https://api.extendedclip.com/expansions/`, the expansion repositories under the `PlaceholderAPI` GitHub organisation, and a web search.

Legend: **VERIFIED** = read in the master source or the plugin.yml/config.yml. **WIKI** = only stated on the wiki, not seen in source. **UNVERIFIED** = could not be checked.

Important caveat: the GitHub repository page reports no release tag and no supported server versions. The "newest release" is therefore taken to be the master branch source. The wiki and the source disagree in places (see section 4).

---

## 0. Architecture summary (what a clone must mirror)

- The plugin itself is a thin host: it contains the replacement engine, the public static API, the `/papi` command router, the eCloud client and the expansion manager. It ships **no** placeholder expansions of its own (config.yml header: "no placeholders ship with the plugin by default", VERIFIED).
- Each placeholder source is a `PlaceholderExpansion` subclass with an identifier (e.g. `player`). It is registered with the host, either from a jar in `plugins/PlaceholderAPI/expansions/` (type EXTERNAL) or from another plugin's jar (type INTERNAL, the default). This is the same model the user's host already has: namespace -> handler.
- Source packages (VERIFIED from tree): `me.clip.placeholderapi` (`PlaceholderAPI`, `PlaceholderAPIPlugin`, `PlaceholderHook`), `commands/` (router, base command, `impl/local/*`, `impl/cloud/*`), `configuration/` (`PlaceholderAPIConfig`, `ExpansionSort`), `events/`, `expansion/` (`PlaceholderExpansion`, `Relational`, `Cacheable`, `Configurable`, `Taskable`, `Cleanable`, `Version`, `NMSVersion`, `VersionSpecific`), `expansion/cloud/CloudExpansion`, `expansion/manager/` (`LocalExpansionManager`, `CloudExpansionManager`), `replacer/` (`Replacer`, `CharsReplacer`), `scheduler/` (Bukkit/Folia/Paper schedulers), `updatechecker/`, `util/` (`ExpansionSafetyCheck`, `Format`, `Msg`, `TimeFormat`, `TimeUtil`, `FileUtil`). Paper-only sources: `src/paper` with `ComponentReplacer`, `ExactReplacer`, `RelationalExactReplacer`, `PAPIComponents`.

---

## 1. Placeholder syntax

### 1.1 Percent placeholders: `%identifier_params%`
- Delimiters: `%` and `%` (Closure.PERCENT, VERIFIED).
- Pattern exposed by the API: `[%]([^%]+)[%]` (`getPlaceholderPattern()`, VERIFIED). Content must be non-empty and must not contain `%`.
- Split: the text between the delimiters is split at the **first underscore** (`CharsReplacer`, VERIFIED). Everything before it is the identifier, everything after it (including further underscores) is the params string. Example: `%player_has_permission_a.b_c%` -> identifier `player`, params `has_permission_a.b_c`.
- A space that occurs **before** the first underscore invalidates the span. The opening character is then emitted literally and scanning resumes after it (VERIFIED). Spaces after the first underscore are allowed in params.
- Span with no underscore at all (e.g. `%foo%`): copied through verbatim, delimiters included (VERIFIED).
- Case: the identifier is lowercased with `Locale.ROOT` for the lookup (VERIFIED). Params are passed through unchanged. Fallback output keeps the original-case identifier.
- Nesting: not supported. Scanning is left to right; the first closing delimiter after the opener ends the span (VERIFIED). Example from source analysis: `%a_%b_c%d%` replaces `%a_%` and then re-scans `b_c%d%`.
- Unclosed opener: the remainder of the text from the opener onward is copied verbatim (VERIFIED).
- Unknown identifier (no expansion registered): the token is left in the text unchanged (VERIFIED, `replacement` stays null and the fallback path restores the token).
- `null` result from an expansion: the token is left in the text unchanged, with original case (VERIFIED).
- Empty string result (`""`): NOT null, so the whole token is replaced with nothing (VERIFIED).
- `containsPlaceholders(text)`: false for null; otherwise true if the string contains at least two `%` characters. It does not check that a valid match exists (VERIFIED).

### 1.2 Bracket placeholders: `{identifier_params}`
- Delimiters: `{` and `}` (Closure.BRACKET, VERIFIED). Same single-pass algorithm as percent placeholders, same first-underscore split, same null/unknown behaviour.
- Pattern: `[{]([^{}]+)[}]` (VERIFIED).
- Applied only through `PlaceholderAPI.setBracketPlaceholders(...)`. A plugin must call this explicitly; percent-only callers do not resolve braces (VERIFIED from API).
- `containsBracketPlaceholders(text)`: false for null; true if a `}` appears after the first `{` (VERIFIED).
- Note: `%parseother_{username}_{placeholder}%` in the wiki uses braces *inside* a percent placeholder as a parameter notation for the docs, not as a real bracket placeholder (WIKI; the real usage is a literal username and placeholder inside the percent token).

### 1.3 Configurable characters
- The delimiter characters are fixed in the `Closure` enum (`{`, `}`, `%`) (VERIFIED). No config key changes them. The `Replacer` interface is internal (`@ApiStatus`-style) and takes a lookup function `String -> PlaceholderExpansion?` (VERIFIED).

### 1.4 Colour and component output
- `config.yml` key `use_adventure_provided_replacer` (default `false`) switches component replacement to Adventure's built-in replacer, for performance or display issues (VERIFIED). Paper-only replacers (`ComponentReplacer`, `ExactReplacer`, `RelationalExactReplacer`) exist in `src/paper` (VERIFIED).

---

## 2. Public API

All in `me.clip.placeholderapi`, VERIFIED from `PlaceholderAPI.java`.

### 2.1 Static methods of `PlaceholderAPI`
- `String setPlaceholders(OfflinePlayer, String)` and `List<String> setPlaceholders(OfflinePlayer, List<String>)`: replaces `%...%` tokens. The list variant returns a new list; a null list throws.
- `String setPlaceholders(Player, String)` and the `Player` list variant: cast to `OfflinePlayer` and delegate.
- `String setBracketPlaceholders(OfflinePlayer, String)` and list variant, plus the `Player` overloads: same for `{...}`.
- `String setRelationalPlaceholders(Player one, Player two, String)` and list variant: resolves `%rel_<identifier>_<params>%`.
- `boolean isRegistered(String identifier)`.
- `Set<String> getRegisteredIdentifiers()`.
- `Pattern getPlaceholderPattern()`, `getBracketPlaceholderPattern()`, `getRelationalPlaceholderPattern()`.
- `boolean containsPlaceholders(String)`, `containsBracketPlaceholders(String)`.
- Deprecated, removal scheduled for 2.13.0 (VERIFIED): `registerExpansion`/`unregisterExpansion` (delegate to expansion `register()`/`unregister()`), `getPlaceholders()` (map of identifier to expansion), `registerPlaceholderHook`/`unregisterPlaceholderHook` (ALWAYS return false and log a warning), `getRegisteredPlaceholderPlugins()`, `getExternalPlaceholderPlugins()` (always null), overloads with `Pattern` or `colorize` parameters (ignored).
- `PlaceholderContainer`: NOT present in the master source tree (VERIFIED by tree listing). Treat as not existing in the current release.

### 2.2 `PlaceholderHook` (abstract, `me.clip.placeholderapi.PlaceholderHook`)
- `@Nullable String onRequest(OfflinePlayer, @NotNull String params)`: the entry point called by the host. Forwards to `onPlaceholderRequest` with the online `Player` or null when offline (VERIFIED).
- `@Nullable String onPlaceholderRequest(Player, @NotNull String params)`: the method subclasses override; base returns null (VERIFIED).

### 2.3 `PlaceholderExpansion` (abstract, extends `PlaceholderHook`)
VERIFIED from source.
- Abstract, must implement: `@NotNull String getIdentifier()` (docs: must not contain `%`, `{}` or `_`), `@NotNull String getAuthor()`, `@NotNull String getVersion()`. Author and version are used only in `equals()`/`toString()`; no validation.
- `@NotNull String getName()`: defaults to the identifier.
- `@Nullable String getRequiredPlugin()`: default returns `getPlugin()` which is null. A non-null value means the expansion is only registered when that plugin is loaded (`canRegister()` checks it).
- `@NotNull List<String> getPlaceholders()`: default empty list. Informational, used for listing.
- `boolean persist()`: default `false`. Return `true` so the expansion survives `/papi reload` (for expansions provided by a dependency plugin, not from the eCloud).
- `boolean canRegister()`: default true if `getRequiredPlugin()` is null or the plugin is found by the plugin manager.
- `boolean register()` / `final boolean unregister()` / `final boolean isRegistered()`: delegate to `LocalExpansionManager`.
- Config helpers (all `final`), reading from `expansions.<identifier>` in PlaceholderAPI's config: `getConfigSection()`, `getConfigSection(path)`, `get(path, def)`, `getInt`, `getLong`, `getDouble`, `getString`, `getStringList`, `getBoolean`, `configurationContains`.
- `getPlaceholderAPI()`: returns the plugin singleton.
- `equals` is true for same instance or same identifier+author+version. `hashCode` is not overridden in source (VERIFIED, potential bug for the clone to avoid).
- Enum `Type { INTERNAL, EXTERNAL }`, field `expansionType` defaulting to INTERNAL (internal API).
- Deprecated, removal 2.13.0: `getPlugin()`, `getDescription()`, `getLink()`.
- Logging helpers `info/warning/severe/log` prefix messages with `[getName()]`.

### 2.4 Optional interfaces an expansion can implement
- `Relational` (VERIFIED): `String onPlaceholderRequest(Player one, Player two, String identifier)`. Called for `%rel_<identifier>_<params>%`. The `identifier` argument is the text after the expansion name.
- `Cacheable` (VERIFIED): `void clear()`. Called when the expansion is unregistered, to clear caches.
- `Configurable` (VERIFIED): `Map<String, Object> getDefaults()`. Defaults are written under `expansions.<identifier>` in `config.yml` before registration.
- `Taskable` (VERIFIED): `void start()` after successful registration, `void stop()` after unregistration. Use for scheduled tasks.
- `Cleanable` exists in the source tree (VERIFIED by path) but its contents were not inspected (UNVERIFIED).

---

## 3. Relational placeholders

- Syntax: `%rel_<expansion>_<params>%` with two players (VERIFIED).
- Pattern: `[%](rel_)([^%]+)[%]` (VERIFIED). There is no bracket relational variant.
- Resolution (`setRelationalPlaceholders`, VERIFIED): the text after `rel_` is split at the first `_`. If there is no underscore (or it is at index 0), the match is skipped. The identifier is lowercased with `Locale.ROOT`. The expansion must exist and implement `Relational`; otherwise the token is left as-is. A null result also leaves the token. All occurrences of the token are replaced in one pass.
- `/papi parserel` requires two targets that are both online. `--null` is not allowed; `me` is allowed (VERIFIED, CommandParse).

---

## 4. `/papi` commands

Root command `placeholderapi`, alias `papi` (VERIFIED, plugin.yml). Default command with no arguments runs `version` (VERIFIED, router).

Permission rule (VERIFIED, `PlaceholderCommand` constructor): each subcommand defaults to `placeholderapi.<label>`. `filterByPermission` hides a command from tab completion if the sender lacks the node. Unlike the rule for the root command, the base class does not block execution; the individual evaluate methods do the check via the router. Permission nodes that are declared in plugin.yml all default to `op`.

| Subcommand | Usage (VERIFIED unless noted) | Permission | Status in master |
|---|---|---|---|
| `help` | `/papi help` | `placeholderapi.help` | Exists (`CommandHelp`). Shows the list of commands. |
| `info` | `/papi info <expansion>` | `placeholderapi.info` | Exists (`CommandInfo`). |
| `list` | `/papi list` | `placeholderapi.list` | Exists. Prints "A total of N placeholder hook(s) are active:" with identifiers sorted alphabetically, 10 per line, comma separated. Empty: "There are no placeholder hooks active!" (VERIFIED). |
| `parse` | `/papi parse {target} {message}` | `placeholderapi.parse` | Exists. Sends the parsed result to the sender. |
| `bcparse` | `/papi bcparse {target} {message}` | Alias of `parse` (same class). UNVERIFIED whether a separate node is checked for aliases; the constructor sets `placeholderapi.parse`. | Exists. Broadcasts via `Bukkit.broadcastMessage`. |
| `cmdparse` | `/papi cmdparse {target} {message}` | Alias of `parse` (same as above) | Exists. Runs the parsed text as a command via `dispatchCommand` as the sender. |
| `parserel` | `/papi parserel {target one} {target two} {message}` | Alias of `parse` | Exists. Relational parse. |
| `reload` | `/papi reload` | `placeholderapi.reload` | Exists. Runs `ExpansionSafetyCheck` first, then reloads config only if the check passes (VERIFIED). The wiki says to run it after eCloud downloads. |
| `version` | `/papi version` | `placeholderapi.version` | Exists (default command). |
| `register` | `/papi register <jar file>` | `placeholderapi.register` | Exists. Registers an expansion jar that must be directly inside `plugins/PlaceholderAPI/expansions/`. Tab completes `.jar` names. Messages: success "Successfully registered expansion", errors for missing file, no expansion class, failure (VERIFIED). |
| `unregister` | `/papi unregister <expansion>` | `placeholderapi.unregister` | Exists (`CommandExpansionUnregister`). Body not inspected (UNVERIFIED argument form). |
| `dump` | `/papi dump` | Default `placeholderapi.dump` by constructor rule, but NOT declared in plugin.yml (UNVERIFIED whether it is enforced) | Exists. Builds a text dump (timestamp UTC, PAPI version, registered expansions with author and version, jars in the expansions folder, Bukkit/server/Java versions, installed plugins with versions) and POSTs it to `https://paste.helpch.at/documents`. Returns the paste URL or a failure message. |
| `ecloud` | see below | `placeholderapi.ecloud` (plugin.yml default op) | Exists. |

### 4.1 `/papi ecloud` subcommands (VERIFIED, `CommandECloud` and plugin.yml)
Permission for each child: `placeholderapi.ecloud.<label>` (VERIFIED from static block). plugin.yml wildcard `placeholderapi.ecloud.*`.

| Subcommand | Usage | Permission |
|---|---|---|
| `status` | `/papi ecloud status` | `placeholderapi.ecloud.status` |
| `list` | `/papi ecloud list <all/{author}/installed> {page}` | `placeholderapi.ecloud.list` |
| `info` | `/papi ecloud info <expansion> {version}` | `placeholderapi.ecloud.info` |
| `placeholders` | `/papi ecloud placeholders <expansion>` | `placeholderapi.ecloud.placeholders` |
| `download` | `/papi ecloud download <expansion> {version}` | `placeholderapi.ecloud.download` |
| `update` | `/papi ecloud update <expansion/all>` | `placeholderapi.ecloud.update` |
| `refresh` | `/papi ecloud refresh` | `placeholderapi.ecloud.refresh` |
| `clear` | `/papi ecloud clear` | `placeholderapi.ecloud.clear` |

- `enable` and `disable`: listed on the wiki, **NOT** present in master (no class in `commands/impl/cloud/`). Treat as UNVERIFIED / not in current source.
- Wiki `ecloud info` and `list` text matches the source.

### 4.2 Permission nodes declared in plugin.yml (VERIFIED)
`placeholderapi.*` (children `placeholderapi.admin`, `placeholderapi.ecloud.*`), `placeholderapi.admin` (children help, info, list, parse, reload, version, register, unregister, updatenotify), `placeholderapi.ecloud.*`, and per-node: `help`, `info`, `list`, `ecloud`, `parse`, `reload`, `version`, `register`, `unregister`, `updatenotify` (notifies of an update), `ecloud.info`, `ecloud.list`, `ecloud.clear`, `ecloud.status`, `ecloud.update`, `ecloud.refresh`, `ecloud.download`, `ecloud.placeholders`. All default `op`. `updatenotify` is declared but no command in the router is tied to it (it is a notification permission, UNVERIFIED where it is checked).

### 4.3 Discrepancies between wiki and source
- `enable`/`disable` on `/papi ecloud`: wiki only.
- `/papi cmdparse`, `bcparse`, `parserel`: present in source as aliases of `parse` (VERIFIED), so they exist in master.
- Wiki says `list` shows bundled expansions. Source prints only registered identifiers (VERIFIED). No bundled ones exist.

---

## 5. config.yml (VERIFIED, master `src/main/resources/config.yml`)

| Key | Default | Notes |
|---|---|---|
| `check_updates` | `true` | Update checker. |
| `cloud_enabled` | `true` | eCloud connection on/off. |
| `cloud_sorting` | `"name"` | Sort order for eCloud lists (`ExpansionSort`). |
| `boolean.true` | `'yes'` | Text used for boolean placeholders that return true. |
| `boolean.false` | `'no'` | Text used for false. |
| `date_format` | `MM/dd/yy HH:mm:ss` | Used by `TimeFormat` for date placeholders. |
| `detect_malicious_expansions` | `true` | `ExpansionSafetyCheck` runs on load/reload. |
| `use_adventure_provided_replacer` | `false` | Use Adventure's replacer instead of the plugin's (performance or display issues). |
| `debug` | `false` | Verbose logging. |
| `expansions` (section) | not present in default file | Created per expansion from `Configurable.getDefaults()` (VERIFIED). |

- Booleans: the true/false words are configurable (above). The wiki mentions a `checkitem` option that enables `give`/`remove` actions, but its key name was not found in the master config (UNVERIFIED).
- No "gui" option exists in the master config (VERIFIED: no such key). The "parse" behaviour is governed by the command section 4 and by each plugin's own config (`setPlaceholders` is called by the consumer, not by PAPI).
- `cloud_allow_unverified_expansions` and `metrics` appear in third-party listings only, not in master (UNVERIFIED for any version).

---

## 6. Built-in and downloadable expansions

### 6.1 Built into the plugin itself
- **None.** The master source tree has no expansion implementation classes outside the `expansion/` API package and `expansion/cloud/CloudExpansion` (VERIFIED from tree). The config header says no placeholders ship by default (VERIFIED). The `player`, `server`, `math`, etc. expansions are separate projects (see 6.2).
- No expansion with a `javascript` or `server` role is bundled. `javascript` and `server` are downloadable expansions (VERIFIED from eCloud and GitHub org listing).

### 6.2 Downloadable expansions (eCloud and GitHub)
Authoritative identifiers and repos (WIKI, VERIFIED for existence in the eCloud listing where marked):

| Identifier | Repo / source | Notes |
|---|---|---|
| player | `PlaceholderAPI/Player-Expansion` | "Adds player placeholders." |
| server | `PlaceholderAPI/Server-Expansion` | "Adds server-related placeholders." |
| world | `PlaceholderAPI/World-Expansion` | Fork used to publish updates. Vault-dependent placeholders. |
| statistic | eCloud (`papi ecloud download statistic`) | Source not checked. |
| math | `codeberg.org/Andre601/Math-Expansion` | Expression evaluator. |
| formatter | `codeberg.org/Andre601/Formatter-Expansion` | Number and text formatting. |
| parseother | eCloud | Parses placeholders for another player. |
| playerlist | `github.com/Tanguygab/PlayerList-PlaceholderAPI-Expansion` | Named player lists. |
| changeoutput | `github.com/Kqliber/Expansion-ChangeOutput` | Conditional output. |
| progress | `github.com/aBo0oDyy/Progress-Expansion` | Progress bars. |
| javascript | `PlaceholderAPI/Javascript-Expansion` | Evaluates JS. Wiki marks it unverified/use at own risk. |
| checkitem | `PlaceholderAPI/CheckItem-Expansion` | Inventory item checks. |
| pinger | `PlaceholderAPI/Pinger-Expansion` | Server ping info. |
| vault | eCloud (wiki section cut off in fetch) | UNVERIFIED placeholder list. |
| luckperms | eCloud; placeholder list is on `luckperms.net/wiki/Placeholders` | Not fetched (UNVERIFIED). |
| essentials | `PlaceholderAPI/Essentials-Expansion` | Wiki examples: `%essentials_afk%`, `%essentials_baltop_rank%`, `%essentials_home_total%`, `%essentials_worth:<material>%`. |
| animations | `github.com/Niall7459/KiteBoard-Documentation/wiki/Animations-and-Modifiers` | Tag-based animated text. |

eCloud listing (VERIFIED, `api.extendedclip.com/expansions/`, page 1 of 11, 272 expansions total): e.g. `player-j17` (Tanguygab), `server-hytale`, `world-hytale`, `player-hytale`, `math-hytale`, `progress-1`, `string-1`, `changeoutput-hytale`, `javascript-1`, `rng-1`, `advancements` (matahombres), `betterstatistics` (Tanguygab), `datetimeformat` (Wyne10). Verified marks are the eCloud's "verified" badge.

### 6.3 Placeholder lists (WIKI, from `wiki.placeholderapi.com/users/placeholder-list/minecraft/`)

The wiki gives placeholder names only. **Return values are UNVERIFIED for every entry below** unless stated otherwise, because the wiki does not document them and the expansion source was not inspected.

#### player (author: PlaceholderAPI, repo Player-Expansion)
`player_allow_flight`, `player_armor_{helmet|chestplate|leggings|boots}_{name|data|durability}`, `player_bed_x|y|z|world`, `player_biome`, `player_biome_capitalized`, `player_block_underneath`, `player_can_pickup_items`, `player_colored_ping`, `player_compass_world|x|y|z`, `player_custom_name`, `player_current_exp`, `player_direction`, `player_direction_xz`, `player_displayname`, `player_list_name`, `player_exp`, `player_exp_to_level`, `player_first_join_date`, `player_first_played`, `player_first_join`, `player_first_played_formatted`, `player_fly_speed`, `player_food_level`, `player_gamemode`, `player_has_empty_slot`, `player_has_played_before`, `player_empty_slots`, `player_has_health_boost`, `player_has_potioneffect_<effect>`, `player_has_permission_<permission>`, `player_health`, `player_health_boost`, `player_health_rounded`, `player_health_scale`, `player_ip`, `player_online`, `player_is_whitelisted`, `player_is_banned`, `player_is_flying`, `player_is_sneaking`, `player_is_sprinting`, `player_is_sleeping`, `player_is_inside_vehicle`, `player_is_op`, `player_item_in_hand`, `player_item_in_hand_{name|data|durability}`, `player_item_in_hand_level_<enchantment>`, `player_item_in_offhand` (+ `_name|_data|_durability|_level_<enchantment>`), `player_locale`, `player_locale_display_name`, `player_locale_short`, `player_locale_country`, `player_locale_display_country`, `player_last_damage`, `player_last_played`, `player_last_join`, `player_last_played_formatted`, `player_last_join_date`, `player_level`, `player_light_level`, `player_max_air`, `player_max_health`, `player_max_health_rounded`, `player_max_no_damage_ticks`, `player_minutes_lived`, `player_name`, `player_no_damage_ticks`, `player_ping`, `player_ping_<playername>`, `player_remaining_air`, `player_saturation`, `player_seconds_lived`, `player_sleep_ticks`, `player_thunder_duration`, `player_ticks_lived`, `player_time`, `player_time_offset`, `player_total_exp`, `player_uuid`, `player_walk_speed`, `player_weather_duration`, `player_world`, `player_world_type`, `player_world_time_12`, `player_world_time_24`, `player_x|y|z`, `player_yaw`, `player_pitch`, `player_absorption`.
Params: `<effect>`, `<permission>`, `<enchantment>`, `<playername>` as shown. Returns: UNVERIFIED.

#### server (repo Server-Expansion)
`server_name`, `server_online`, `server_version`, `server_max_players`, `server_unique_joins`, `server_uptime`, `server_ram_used`, `server_ram_free`, `server_ram_total`, `server_ram_max`, `server_tps`, `server_tps_1`, `server_tps_5`, `server_tps_15`, `server_tps_1_colored`, `server_tps_5_colored`, `server_tps_15_colored`, `server_online_<world>`, `server_has_whitelist`, `server_total_chunks`, `server_total_living_entities`, `server_total_entities`, `server_time_<SimpleDateFormat>`, `server_countdown_<SimpleDateFormat>_<time>`. Returns: UNVERIFIED.

#### math
- `math_<expression>` - evaluates an arithmetic expression.
- `math_[precision]:[rounding]_<expression>` - same with precision and rounding mode.
Returns: UNVERIFIED (result is presumably the numeric value formatted with the given precision).

#### formatter (codeberg Andre601/Formatter-Expansion)
- `formatter_number_format_<number>`; `formatter_number_format_[locale]:[pattern]_<number>`
- `formatter_number_from:<timeunit>_to:<timeunit>_<number>`
- `formatter_number_round_<number>`; `formatter_number_round_[precision]:[roundingmode]_<number>`
- `formatter_number_shorten_<number>`; `formatter_number_shorten_<rounding_mode>_<number>`
- `formatter_number_time_<number>`; `formatter_number_time_<timeunit>_<number>`
- `formatter_text_capitalize_<text>`; `formatter_text_capitalize_<option>_<text>`
- `formatter_text_length_<text>`
- `formatter_text_lowercase_<text>`, `formatter_text_uppercase_<text>`
- `formatter_text_replace_[target]_[replacement]_<text>`
- `formatter_text_substring_[start]:[end]_<text>`
Returns: UNVERIFIED.

#### parseother
- `parseother_{username}_{placeholder_without_percent_signs}`
- `parseother_unsafe_{placeholder_for_username}_{placeholder_without_percent_signs}`
- `parseother_{uuid}_{placeholder_without_percent_signs}`
- `parseother_unsafe_{placeholder_for_uuid}_{placeholder_without_percent_signs}`
The braces are placeholders in the docs; the real token has the literal username or UUID. The "unsafe" variants take a placeholder for the target. Returns: the inner placeholder resolved for the other player (UNVERIFIED detail).

#### playerlist
- `playerlist_<listName>_<list|amount|#>` - the list of names, count, or a numbered entry (UNVERIFIED for `#` semantics). Lists are configured in the expansion's config (UNVERIFIED).

#### changeoutput
- `changeoutput_<options>_input:<input>_matcher:<matcher>_ifmatch:<output-if-matched>_else:<output-if-not-matched>`
- Options: `equals`, `ignorecase`, `ignorecolor`, `contains`, `>=`, `>`, `<=`, `<`.
Returns: `ifmatch` text if the comparison holds, else `else` text (per the option semantics, UNVERIFIED details).

#### progress
- `progress_bar_{placeholder}` - bar for a numeric placeholder value.
- Options appended as `_c:<completed symbol>`, `_p:<progress symbol>`, `_r:<remaining symbol>`, `_l:<max length>`, `_m:<max value>`, `_fullbar:<text>`.
Returns: the bar string (UNVERIFIED defaults).

#### statistic (eCloud)
- Generic: `statistic_<StatisticType>`.
- With parameters: `statistic_mine_block:<material>`, `statistic_use_item:<item>`, `statistic_break_item:<item>`, `statistic_craft_item:<item>`, `statistic_kill_entity:<mob>`, `statistic_entity_killed_by:<mob>`.
- Without parameters (wiki list, abbreviated where many follow the same pattern): `mob_kills`, `mine_block`, `use_item`, `break_item`, `craft_item`, `ticks_played`, `seconds_played`, `minutes_played`, `hours_played`, `days_played`, `time_played` with `:seconds|:minutes|:hours|:days` suffixes, `animals_bred`, `armor_cleaned`, `banner_cleaned`, `beacon_interacted`, `boat_one_cm`, `brewingstand_interaction`, `cake_slices_eaten`, `cauldron_filled`, `cauldron_used`, `chest_opened`, `climb_one_cm`, `crafting_table_interaction`, `crouch_one_cm`, `damage_dealt`, `damage_taken`, `deaths`, `dispenser_inspected`, `dive_one_cm`, `drop`, `dropper_inspected`, `enderchest_opened`, `fall_one_cm`, `fish_caught`, `flower_potted`, `fly_one_cm`, `furnace_interaction`, `hopper_inspected`, `horse_one_cm`, `item_enchanted`, `jump`, `junk_fished`, `leave_game`, `minecart_one_cm`, `noteblock_played`, `noteblock_tuned`, `pig_one_cm`, `player_kills`, `record_played`, `sprint_one_cm`, `swim_one_cm`, `talked_to_villager`, `time_since_death`, `ticks_since_death`, `seconds_since_death`, `minutes_since_death`, `hours_since_death`, `days_since_death`, `traded_with_villager`, `trapped_chest_triggered`, `walk_one_cm`, `sleep_in_bed`, `sneak_time`, `aviate_one_cm` (all prefixed `statistic_`). Returns: UNVERIFIED.

#### world (repo World-Expansion)
`world_biome`, `world_nearbyEntities_<radius>`, `world_total`, `world_name_<world>` (wrap world names with `*` to handle `_` in names, e.g. `world_name_*world_the_end*`, added 1.2.2), `world_seed_<world>`, `world_sealevel_<world>`, `world_time_<world>`, `world_timein12_<world>`, `world_canpvp_<world>`, `world_thunder_<world>`, `world_animalallowed_<world>`, `world_monsterallowed_<world>`, `world_difficulty_<world>`, `world_players_<world>`, `world_players_<group>_<world>` (Vault), `world_haspermission_<permission>_<world>`, `world_playerexist_<player>_<world>`, `world_isgamerule_<gamerule>_<world>`, `world_recentjoin_<world>`, `world_recentquit_<world>`, `world_totalbalance_<world>` (needs an economy provider such as EssentialsX). `$` means the local world (VERIFIED, World README). Returns: UNVERIFIED.

#### checkitem (CheckItem-Expansion)
- `checkitem_<modifiers>` - true/false whether the player has a matching item.
- `checkitem_amount_<modifiers>` - amount held.
- `checkitem_remove_<modifiers>` - removes matching items (disabled by default; enabled in PAPI config, key UNVERIFIED).
- `checkitem_give_<modifiers>` - gives items; returns count not given (disabled by default).
- `checkitem_getinfo:<slot>_<modifiers>` - item info for a slot, separated by ` &r`.
- Modifiers: `namecontains:`, `namestartswith:`, `nameequals:`, `mat:`, `amt:`, `data:` (1.12 and older), `custommodeldata:` (1.14+), `lorecontains:`, `loreequals:`, `matcontains:`, `enchantments:<ench=lvl>;<ench>`, `enchanted`, `potiontype:`, `potionextended:`, `potionupgraded:`, `strict`, `inhand` (`:main`/`:off`), `inslot:`, `nbtstrings:<k>=<v>;...`, `nbtints:<k>=<v>;...`.

#### pinger (Pinger-Expansion)
`pinger_gameversion_<host:port>`, `pinger_version_<host:port>`, `pinger_online_<host:port>`, `pinger_isonline_<host:port>` (same result as online), `pinger_max_<host:port>`, `pinger_players_<host:port>`, `pinger_motd_<host:port>`, `pinger_pingversion_<host:port>`. Needs one to two minutes to warm up after install (WIKI). Returns: UNVERIFIED.

#### javascript
`javascript_<your identifier>` - runs a JS placeholder script defined by the server admin. Wiki says unverified, use at own risk. Returns: UNVERIFIED.

#### animations
`animations_<tag>Text</tag>`, `animations_<tag option>Text</tag>`, `animations_<tag option=:value>Text</tag>`. Inside tags use `{player_name}` rather than `%player_name%` (WIKI). Returns: UNVERIFIED.

#### essentials, vault, luckperms
- essentials: examples above (WIKI); full list not fetched (UNVERIFIED).
- vault and luckperms: lists not retrieved from the wiki (fetch was truncated). LuckPerms placeholder docs live at `https://luckperms.net/wiki/Placeholders` (WIKI, not fetched).

---

## 7. Events (`me.clip.placeholderapi.events`, VERIFIED)

Events are Bukkit `Event` subclasses with a static `getHandlerList()`.

| Event | Cancellable | Fired | Accessors |
|---|---|---|---|
| `ExpansionRegisterEvent` | yes (`Cancellable`, `isCancelled`/`setCancelled`) | When an expansion is about to be registered. If cancelled, it is not added to the registry. | `getExpansion()` |
| `ExpansionUnregisterEvent` | no | Before the expansion's listeners, tasks and cache are cleared. | `getExpansion()` |
| `ExpansionsLoadedEvent` | no | After all expansions have loaded; fires again on every PAPI reload. | `getExpansions()` (unmodifiable list, excludes manually registered ones) |
| `PlaceholderHookUnloadEvent` | no | Marked `@Deprecated`, "no longer used". Constructor `(String plugin, PlaceholderHook)`; accessors `getHookName()`, `getHook()`. | |
| `PlaceholderAPIReloadEvent` | - | NOT present in master source (VERIFIED by events folder listing). | |

---

## 8. Features worth cloning

Target context: host already resolves `%namespace_params%`; each plugin registers a namespace with a function `(player, params) -> Option<String>`. Ranking is for that host only. P0 = required for the clone to work as a PlaceholderAPI replacement. P1 = expected by server admins and plugin authors. P2 = nice to have or out of scope for this host model.

| Rank | Feature | Why / how to map to the host |
|---|---|---|
| P0 | `%namespace_params%` split on first underscore, lowercase identifier, params untouched | Host already does this; confirm it matches (first underscore, case of params kept). |
| P0 | Null result leaves the token in place; empty string replaces it with nothing | Map `None` -> keep token, `Some("")` -> empty. Required for compatibility. |
| P0 | Unknown identifier leaves the token in place | Host behaviour; confirm. |
| P0 | Consumer API: `set_placeholders(player: Option, text)` and list variant, plus `contains_placeholders` | Plugins call this to resolve text. Also expose `is_registered` and `registered_identifiers`. |
| P0 | Expansion trait with identifier, author, version, `persist`, `can_register` (required plugin check), `on_request(player: Option, params)` | Mirror `PlaceholderExpansion` minimal surface. `persist` decides survival on reload. |
| P0 | `/papi`-style admin commands: `list`, `info`, `parse` (targets: player name, `me`, `--null`), `reload`, `version`, `help` | Core admin tooling; `parse` is the main debugging aid. |
| P0 | Per-subcommand permission nodes `<root>.<label>` with an admin wildcard | Same permission model; keep `<root>.admin` and `<root>.<sub>`. |
| P1 | Bracket syntax `{namespace_params}` as opt-in second replacer | Host does not resolve braces; implement a second pass only when the caller asks for it. |
| P1 | Relational `%rel_<ns>_<params>%` | Needs two players. Host model gives only one player; add a two-player trait `(player_a, player_b, params)` only if the host can supply both. Otherwise P2. |
| P1 | `register` / `unregister` at runtime for external expansion files | Host model: a plugin registers its namespace directly, so the admin command maps to "list and unlist namespace". Full jar loading is P2. |
| P1 | Config defaults per expansion under an `expansions.<ns>` section, with config helpers (`get`, `get_string`, `get_bool`, etc.) | Lets a namespace ship its own defaults via the host config. |
| P1 | Config keys: `debug`, `check_updates`, `date_format` (used by time placeholders), boolean words `yes`/`no` | Simple config; `date_format` matters for `server_time`-style placeholders. |
| P1 | `persist` and reload semantics (`/papi reload` keeps persistent expansions) | Keep the flag so a dependency-provided namespace survives a config reload. |
| P1 | `Cacheable.clear()` and `Taskable.start()/stop()` lifecycle hooks | Map to plugin load/unload callbacks. |
| P1 | Events: `ExpansionRegisterEvent` (cancellable), `ExpansionUnregisterEvent`, `ExpansionsLoadedEvent` | Useful for other plugins; implement as host events, cancellation only for register. |
| P2 | eCloud download, cache, version checks, `ecloud update`/`status` | Requires a remote service and a trust model; out of scope for a local host. Note that `ExpansionSafetyCheck` is a related safety feature. |
| P2 | `ecloud enable`/`disable`, `ecloud placeholders` listing | Depends on eCloud (P2). |
| P2 | `dump` (paste upload of server, plugin and expansion details) | Simple to add later; needs a paste endpoint choice. |
| P2 | `detect_malicious_expansions` scan | Only relevant when loading jars (not applicable to a namespace-function host). |
| P2 | `use_adventure_provided_replacer` and component-aware replacement | Paper/Adventure specific; not applicable to Rust. |
| P2 | Built-in namespaces (math, formatter, player, server, world, progress, changeoutput, checkitem, pinger, parseother, playerlist, statistic) | Implement as optional namespace plugins on top of the host. The math/formatter/progress/changeoutput ones are cheap to reimplement; player/server/world/checkitem depend on the game API. Placeholder lists above are the spec. |
| P2 | `parseother` (resolve another player's placeholder inside a placeholder) | Only if the host exposes a lookup by player name/UUID. |
| P2 | Optional-dependency pattern: consumers call the API only if the host is present, and expansions check `can_register` against a required plugin | Keep this in mind for the clone's design: the clone must be optional for its consumers, so consumers should resolve text through a trait object that falls back to a no-op when the host is absent. |

### Open items (UNVERIFIED)
- Exact return values for almost all expansion placeholders (sections 6.3). Each expansion's source repo needs to be read individually.
- Vault and LuckPerms placeholder lists (wiki truncated).
- `/papi unregister` argument form and `bcparse`/`cmdparse`/`parserel` permission check on aliases.
- The `dump` permission enforcement (not in plugin.yml).
- Whether `PlaceholderAPI` master equals the most recent published release (no release tag was visible on GitHub).
