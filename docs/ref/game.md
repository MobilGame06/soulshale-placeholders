# Game expansions: `player`, `server`, `world`, `time`

These four expansions read the snapshot (a copy of player, world and server data that a task refreshes
every `snapshot.refresh_ticks` ticks, 20 by default) or the clock. They never call the server themselves, so
they answer on any thread. Code: `src/expansions/game/`. The index of all namespaces is
[PLACEHOLDERS.md](../PLACEHOLDERS.md).

This page lists 148 placeholders: `player` 76, `server` 25, `world` 31, `time` 16. These are exactly the
entries `/papi info <expansion>` prints. A few more spellings are accepted; they are named in the row of the
placeholder they belong to (aliases) or in the notes of the section.

## How to read the tables

* **Needs**: `player` means the text must be resolved for an online player (`/papi parse me ...`, a named
  player, or the player a plugin passes). Without one, or for an offline player, the text stays as written.
  `-` means no player is needed.
* **Age** (how old the value can be):
  * `snapshot`: copied by the refresh task, so up to `snapshot.refresh_ticks` ticks old (20 ticks = 1 second
    by default).
  * `player task`: copied by a task that runs on the player's own owner (the SDK reads health, food,
    XP, abilities, the inventory and statistics only there), every `snapshot.player_refresh_ticks` ticks (20 by
    default), so up to that many ticks old. A player has no such values until the task ran for the first time
    (about one tick after the join): the placeholders stay as written until then. A read that fails keeps the
    previous value.
  * `live`: computed from the clock on every request, never old.
  * `join`: set when the player joins and not refreshed (name, UUID) or set by an event (locale).
  * `join (file)`: read from the player's data file on a background thread right after the join. Until it
    has been read the value is unknown and the placeholder stays as written.
* **Unresolved** means the text stays exactly as written (for example `%player_x%`). It is never replaced by an
  error text. An empty answer (`Some("")`) replaces the placeholder with nothing; the tables say so where it
  happens.
* The example outputs come from the unit-test fixture (player Steve in world `World`, TPS 19.87654, and so on)
  or are computed with the real function.

Rules for all four expansions:

* Fixed keywords are case-insensitive (`%player_NAME%` works). World and player names keep their case; they
  are matched ignoring ASCII case, and a world prints as the world spells it.
* Unknown keywords, a trailing underscore (`%world_players_%`) and unknown worlds do not resolve.
* Booleans print the configured words (`format.true_text` / `format.false_text`, default `yes` / `no`).
* Values are plain text. Legacy `&` colour codes appear only where the table says so.
* Dates use `format.date_format` and `format.utc_offset_minutes`. Patterns use the plugin's date formatter:
  `yyyy yy MMM MM M dd d EEE HH H mm ss SSS`; text in `'single quotes'` is literal.
* Numbers with decimals use `format.number_decimals` (default 2).
* A placeholder cannot contain white space when you type it (`%player_name x%` is not a placeholder).

## player

The player the text is for. Author `soulshale`, version `1.0.2`, persistent. 79 placeholders.

| Placeholder | Needs | Age | Returns | Missing / unknown | Example |
|---|---|---|---|---|---|
| `%player_name%` | player | join | The player's name | Unresolved without an online player | `Steve` |
| `%player_displayname%` (alias `%player_display_name%`) | player | snapshot | The chat name (Bukkit's display name) with `&` codes for its colours and decorations, read with `Player::display_name`. Without a plugin that sets a display name it is the player name. Needs Soulshale beta.38 or newer | Unresolved without an online player. If the read fails or is empty the previous value (first the name) stays | `&c[Admin] &fSteve` |
| `%player_displayname_plain%` (alias `%player_display_name_plain%`) | player | snapshot | The same without codes | as `%player_displayname%` | `[Admin] Steve` |
| `%player_listname%` (alias `%player_list_name%`) | player | snapshot | The name of the tab list with `&` codes for its colours and decorations, read with `Player::list_name`. Without a plugin that sets one it is the player name | Unresolved without an online player. If the read fails or is empty the previous value (first the name) stays | `&6[VIP] &fSteve` |
| `%player_listname_plain%` (alias `%player_list_name_plain%`) | player | snapshot | The same without codes | as `%player_listname%` | `[VIP] Steve` |
| `%player_handshake_host%` | player | join | The host the client typed, exactly as its handshake carried it (the SDK's `LoginEvent::handshake_host`): host and port (`mc.example.org:25565`, as the host reports them). Clients since 26.4 append what the player typed when it leads elsewhere (`mc.example.org.?_o=example.org%3A25565:25565`). Control characters, `&` and `§` are removed (the client chooses these bytes) and it is cut at 255 characters. Stored from the login event until the player leaves | Unresolved without an online player, when the client sent no host, and for a player who was already online when the plugin started (no login event was seen) | `127.0.0.1:25565` |
| `%player_uuid%` | player | join | UUID, lower case, with hyphens | Unresolved without an online player | `00000000-0000-0000-0000-000000000001` |
| `%player_online%` | - | live | The configured yes/no word: whether the player is in the snapshot. Works for an offline UUID | Unresolved only when no player is given at all; an offline player gives `no` | `yes` |
| `%player_ping%` | player | snapshot | Latency in ms | Unresolved without an online player | `42` |
| `%player_ping_<player>%` | - | snapshot | Ping of another online player, by name (case ignored). Needs no own player | Unresolved when the player is offline, unknown or the name is empty | `%player_ping_Alex%` gives `0` |
| `%player_colored_ping%` | player | snapshot | The ping with a legacy colour code in front: `&a` up to 75, `&e` up to 150, else `&c` | Unresolved without an online player | `&a42` |
| `%player_gamemode%` | player | snapshot | Lower-case mode name: `survival`, `creative`, `adventure`, `spectator` | Unresolved without an online player | `creative` |
| `%player_gamemode_id%` | player | snapshot | 0 survival, 1 creative, 2 adventure, 3 spectator | Unresolved without an online player | `1` |
| `%player_world%` | player | snapshot | Name of the player's world | Unresolved until the player's world is known (first refresh after the join) | `World` |
| `%player_world_type%` | player | snapshot | `normal`, `nether`, `the_end` or `custom`, from the dimension | Unresolved while the dimension is unknown | `normal` |
| `%player_dimension%` | player | snapshot | Dimension key | Unresolved while the dimension is unknown | `minecraft:overworld` |
| `%player_x%` | player | snapshot | X as a block coordinate (rounded down). Alias `%player_blockx%` (listed separately below) | Unresolved if the value is not a finite number | `10` |
| `%player_y%` | player | snapshot | Y as a block coordinate (rounded down) | as `%player_x%` | `64` |
| `%player_z%` | player | snapshot | Z as a block coordinate (rounded down). `-3.2` gives `-4` | as `%player_x%` | `-4` |
| `%player_blockx%` | player | snapshot | Same as `%player_x%` | as `%player_x%` | `10` |
| `%player_blocky%` | player | snapshot | Same as `%player_y%` | as `%player_x%` | `64` |
| `%player_blockz%` | player | snapshot | Same as `%player_z%` | as `%player_x%` | `-4` |
| `%player_x_rounded%` | player | snapshot | X rounded to the nearest integer (`10.7` gives `11`) | as `%player_x%` | `11` |
| `%player_y_rounded%` | player | snapshot | Y rounded to the nearest integer | as `%player_x%` | `64` |
| `%player_z_rounded%` | player | snapshot | Z rounded to the nearest integer (`-3.2` gives `-3`) | as `%player_x%` | `-3` |
| `%player_x_exact%` | player | snapshot | X with `format.number_decimals` decimals | as `%player_x%` | `10.70` |
| `%player_y_exact%` | player | snapshot | Y with `format.number_decimals` decimals | as `%player_x%` | `64.00` |
| `%player_z_exact%` | player | snapshot | Z with `format.number_decimals` decimals | as `%player_x%` | `-3.20` |
| `%player_yaw%` | player | snapshot | Yaw in degrees with `format.number_decimals` decimals | Unresolved if not finite | `90.00` |
| `%player_pitch%` | player | snapshot | Pitch in degrees with `format.number_decimals` decimals | Unresolved if not finite | `-12.50` |
| `%player_direction%` (alias `%player_facing%`, listed separately below) | player | snapshot | 8-way facing from the yaw: `South`, `South West`, `West`, `North West`, `North`, `North East`, `East`, `South East`. Yaw 0 looks south, 90 west, 180 north, 270 east | Unresolved if the yaw is not finite | `West` |
| `%player_direction_short%` | player | snapshot | `S SW W NW N NE E SE` | as `%player_direction%` | `W` |
| `%player_direction_xz%` | player | snapshot | 4-way facing with the axis, like PlaceholderAPI: `South (+Z)`, `West (-X)`, `North (-Z)`, `East (+X)` | as `%player_direction%` | `West (-X)` |
| `%player_facing%` | player | snapshot | Same as `%player_direction%` | as `%player_direction%` | `West` |
| `%player_is_op%` | player | snapshot | Whether the operator level is above 0 (yes/no word) | Unresolved without an online player | `yes` |
| `%player_op_level%` | player | snapshot | Operator level 0 to 4 | Unresolved without an online player | `4` |
| `%player_is_alive%` | player | snapshot | yes/no word | Unresolved without an online player | `yes` |
| `%player_is_spectator%` | player | snapshot | yes/no word | Unresolved without an online player | `no` |
| `%player_locale%` | player | join (event) | The client language as reported, lower case | Unresolved until the client sent its language | `de_de` |
| `%player_locale_short%` | player | join (event) | Language part (before `_` or `-`), lower case | Unresolved until the locale is known | `de` |
| `%player_locale_country%` | player | join (event) | Country part, upper case | Unresolved if the locale is unknown or has no country (`tlh`, `en_`) | `DE` |
| `%player_has_played_before%` | player | join (file) | yes/no word: the first join was more than 60 seconds before this session began | Unresolved while the first join is unknown (the data file has not been read, or the player is new) | `yes` |
| `%player_first_played%` | player | join (file) | First join, epoch milliseconds | Unresolved while unknown | `1700000000000` |
| `%player_first_played_formatted%` | player | join (file) | First join formatted with `format.date_format` | Unresolved while unknown | `2023-11-14 22:13:20` |
| `%player_first_join_date%` (alias `%player_first_join%`) | player | join (file) | Same as `%player_first_played_formatted%` | Unresolved while unknown | `2023-11-14 22:13:20` |
| `%player_last_played%` | player | join (file) | The previous session's save time, epoch milliseconds | Unresolved while unknown | `1700100000000` |
| `%player_last_played_formatted%` | player | join (file) | The same, formatted | Unresolved while unknown | `2023-11-16 02:00:00` |
| `%player_last_join_date%` (alias `%player_last_join%`) | player | join (file) | Same as `%player_last_played_formatted%` | Unresolved while unknown | `2023-11-16 02:00:00` |
| `%player_join_time%` | player | join | When this session began, formatted | Unresolved without an online player | `2023-11-17 05:46:40` |
| `%player_join_ms%` | player | join | When this session began, epoch milliseconds | Unresolved without an online player | `1700200000000` |
| `%player_session_time%` | player | live | Session length as `1d 2h 3m 4s` (zero units skipped, `0s` at the start). Never negative | Unresolved without an online player | `1h 2m 5s` |
| `%player_session_seconds%` | player | live | Session length in whole seconds | Unresolved without an online player | `3725` |
| `%player_session_minutes%` | player | live | Session length in whole minutes | Unresolved without an online player | `62` |
| `%player_session_ms%` | player | live | Session length in milliseconds | Unresolved without an online player | `3725000` |
| `%player_time%` | player | snapshot | Time of day (ticks) of the player's world | Unresolved if the player's world is not in the world list | `6000` |
| `%player_world_time_12%` | player | snapshot | Clock of the player's world, 12 hour, tick 0 is 06:00 | as `%player_time%` | `12:00 PM` |
| `%player_world_time_24%` | player | snapshot | Clock of the player's world, 24 hour | as `%player_time%` | `12:00` |
| `%player_health%` | player | player task | Health in hearts times two (20 is full), `format.number_decimals` decimals | Unresolved until the player's task ran once, and for NaN, infinity or a negative value | `18.50` |
| `%player_health_rounded%` | player | player task | Health rounded to a whole number | as `%player_health%` | `19` |
| `%player_max_health%` | player | player task | Maximum health, with decimals | as `%player_health%` | `20.00` |
| `%player_food_level%` | player | player task | Food level, 0 to 20 | Unresolved until read and for a negative value | `17` |
| `%player_saturation%` | player | player task | Saturation, with decimals | as `%player_health%` | `4.25` |
| `%player_level%` | player | player task | Experience level | Unresolved until read and for a negative value | `30` |
| `%player_exp%` | player | player task | Total experience points (same as `%player_total_exp%`) | as `%player_level%` | `1395` |
| `%player_total_exp%` | player | player task | Total experience points | as `%player_level%` | `1395` |
| `%player_current_exp%` | player | player task | Points gathered in the current level, from the level and the progress (Vanilla's level table) | Unresolved until read, for a negative level, a level above 1000000 or a progress that is not a number | `56` |
| `%player_exp_to_level%` | player | player task | Points still missing for the next level | as `%player_current_exp%` | `56` |
| `%player_exp_progress%` | player | player task | Progress to the next level, 0 to 1 (clamped), with decimals | Unresolved until read or for a progress that is not a number | `0.50` |
| `%player_air%` | player | player task | Air in ticks (300 is full, negative while drowning) | Unresolved until read | `300` |
| `%player_fire_ticks%` | player | player task | Ticks the player will keep burning, never below 0 | Unresolved until read | `0` |
| `%player_is_flying%` | player | player task | yes/no word: flying now | Unresolved until read | `no` |
| `%player_is_sneaking%` | player | player task | yes/no word: the sneak key is held | Unresolved until read | `yes` |
| `%player_is_sprinting%` | player | player task | yes/no word | Unresolved until read | `no` |
| `%player_held_item_slot%` | player | player task | Selected hotbar slot, 0 to 8 | Unresolved until read or for a value outside 0 to 8 | `3` |
| `%player_held_item%` | player | player task | Item id of the main hand; `minecraft:air` for an empty hand | Unresolved until the read ran or when it failed | `minecraft:diamond_sword` |
| `%player_held_item_amount%` | player | player task | Item count in the main hand, 0 for an empty hand | Unresolved until the read ran or when it failed | `1` |
| `%player_statistic_<name>%` | player | player task | A statistic from the `snapshot.statistics` list, by its name in lower case (`%player_statistic_minecraft.custom:minecraft.jump%`; the colon spelling `minecraft:custom:minecraft:jump` answers the same value) | Unresolved when the name is not listed in `snapshot.statistics`, when the statistic could not be read (unknown name) or before the first read | `5` |
| `%player_playtime%` | player | player task | Play time in whole seconds, from the statistic `minecraft.custom:minecraft.play_time` (counted in ticks) | Unresolved while that statistic is not in `snapshot.statistics` (it is by default) or not read yet | `3600` |
| `%player_playtime_formatted%` | player | player task | The same as `1d 2h 3m 4s` (zero units skipped, `0s` for none) | as `%player_playtime%` | `1h` |

Notes:

* `%player_online%` is the only player placeholder that answers for an offline player.
* `has_played_before` is false for a first join in the last 60 seconds before the session started; with an
  unknown first join it stays unresolved rather than guessing `no`.
* `first_played`, `last_played` and the `*_formatted` / `*_join_date` forms come from the player's data file,
  which is read once at join on a background thread.

Statistics (`snapshot.statistics`):

* Only the statistics listed in `config.toml` are read, at most 32 (invalid, duplicate and surplus entries are
  dropped with a warning). The default list holds `minecraft.custom:minecraft.play_time`.
* Names are normalized (lower case, at most 64 bytes, letters, digits and `_ . / -`, no empty parts). The
  dotted scoreboard-criteria spelling `minecraft.custom:minecraft.jump` is the one verified against a live
  server and is canonical. The colon spelling `minecraft:custom:minecraft:jump` (also
  `minecraft:mined:minecraft:stone`) is converted to it, in the config list and in
  `%player_statistic_<name>%`; both spellings in the list collapse into one entry (before the cap of 32) and
  answer the same value. Any other shape is rejected. The list is read when a task starts, so `/papi reload`
  applies a change.
* An empty main hand answers `minecraft:air` and `0` for `%player_held_item%` and
  `%player_held_item_amount%` (also when the SDK reports the stack as empty, as the air item, or with count
  0); they stay unresolved only before the first read or when reading the slot failed.
* A statistic is read once per period for every online player: keep the list short.
* The task restarts after a respawn. If it ever stops writing (the entity it ran for is gone), the snapshot
  refresh restarts it after about ten seconds.

Not available (the SDK gives no cross-thread access or no getter): sleeping, armor, potion effects, biome, light
level, bed and compass position, IP address, client brand, whitelist and ban state, `has_permission` (use the permissions plugin's namespace, see [PLACEHOLDERS.md](../PLACEHOLDERS.md)),
`custom_name`.

## server

Needs no player. Author `soulshale`, version `1.0.2`, persistent. 44 placeholders.

| Placeholder | Needs | Age | Returns | Missing / unknown | Example |
|---|---|---|---|---|---|
| `%server_online%` | - | snapshot | Players online | Always resolves (0 before the first refresh) | `2` |
| `%server_online_<world>%` | - | snapshot | Players in a world (by name; `*...*` protects `_`) | Unresolved for an unknown world. `$` (own world) does not work here because no player is used | `%server_online_World%` gives `1` |
| `%server_max_players%` | - | snapshot | Slot limit | Always resolves (0 before the first refresh) | `20` |
| `%server_tps%` | - | snapshot | Ticks per second, never above the tick rate (20 when the rate is unknown), `format.number_decimals` decimals | Unresolved before the first refresh and for a value that is not a finite non-negative number | `19.88` |
| `%server_tps_colored%` | - | snapshot | The TPS with a colour code: `&a` from 18, `&e` from 15, else `&c` | as `%server_tps%` | `&a19.88` |
| `%server_mspt%` | - | snapshot | Average milliseconds per tick over the last 100 ticks (the host's `ServerStats.mspt`, so it already is the average) | as `%server_tps%` | `12.35` |
| `%server_mspt_colored%` | - | snapshot | MSPT with a colour code: `&a` up to 40, `&e` up to 50, else `&c` | as `%server_tps%` | `&a12.35` |
| `%server_tps_1m%`, `%server_tps_5m%` | - | snapshot | Ticks per second over the last minute (1200 ticks) or five minutes (6000 ticks, the longest window the host keeps), from the host's `tick_window`; never above the tick rate, `format.number_decimals` decimals | Unresolved before the first refresh, while fewer ticks ran than the window holds (the first minute, or five minutes, after the server started), when the host's read fails, and for a figure that is not a finite non-negative number | `19.95` |
| `%server_tps_1m_colored%`, `%server_tps_5m_colored%` | - | snapshot | The same with the colour code of `%server_tps_colored%` (`&a` from 18, `&e` from 15, else `&c`) | as `%server_tps_1m%` | `&a19.95` |
| `%server_mspt_mean%`, `%server_mspt_median%`, `%server_mspt_p95%`, `%server_mspt_min%`, `%server_mspt_max%` | - | snapshot | Milliseconds per tick over the last minute: the mean, the median, the 95th percentile, the shortest and the longest tick. Add `_1m` or `_5m` to choose the window: `%server_mspt_max_5m%` | as `%server_tps_1m%` | `3.21` |
| `%server_mspt_<stat>_colored%`, `%server_mspt_<stat>_<1m\|5m>_colored%` | - | snapshot | Any of the five with the colour code of `%server_mspt_colored%` (`&a` up to 40, `&e` up to 50, else `&c`). `<stat>` is `mean`, `median`, `p95`, `min` or `max` | as `%server_tps_1m%` | `&a3.21` |
| `%server_tick%` | - | snapshot | Tick counter | Unresolved before the first refresh | `123456` |
| `%server_tick_rate%` | - | snapshot | Target ticks per second with decimals | as `%server_tps%` | `20.00` |
| `%server_memory_used%` | - | snapshot | Memory the server process uses (resident set, the working set on Windows), in bytes, from the host's `server::resources()` | Unresolved when the platform does not report it and until the first reading exists (a moment after start) | `1610612736` |
| `%server_memory_used_formatted%` | - | snapshot | The same in binary units (`B`, `KiB`, `MiB`, `GiB`, `TiB`, `PiB`, `EiB`) with `format.number_decimals` decimals (none for plain bytes). A value that would round up to 1024 moves to the next unit | as `%server_memory_used%` | `1.50 GiB` |
| `%server_memory_limit%` | - | snapshot | The memory limit of the container, service or job the server runs in, in bytes | Unresolved without a limit (the host reports none or 0), when the platform does not report it and until the first reading exists | `4294967296` |
| `%server_memory_limit_formatted%` | - | snapshot | The same in binary units, as `%server_memory_used_formatted%` | as `%server_memory_limit%` | `4.00 GiB` |
| `%server_memory_percent%` | - | snapshot | Memory used as a percentage of the limit, `format.number_decimals` decimals, not capped at 100 | Unresolved when the usage or the limit is missing, or the limit is 0 | `37.50` |
| `%server_cpu_used%` | - | snapshot | Cores the server process uses, on average over the last few seconds (`1.50`: one and a half cores busy), `format.number_decimals` decimals | Unresolved when the platform does not report it, for a value that is not a finite non-negative number and until the first reading exists (a second after start) | `1.50` |
| `%server_cpu_max%` | - | snapshot | Cores the server may use: its CPU quota (may be a fraction), else the CPUs it may run on | Unresolved when unknown or not above 0 | `4.00` |
| `%server_cpu_percent%` | - | snapshot | CPU use as a percentage of the cores it may use (not capped at 100) | Unresolved when either figure is missing | `37.50` |
| `%server_motd%` | - | snapshot | The server list text (`server::motd()`: what a plugin last set, else the configured one), flattened from its JSON component to text with `&` codes (`&6`, `&#rrggbb`, `&l`, ...). A literal `&` before a code letter is doubled; a literal `&#rrggbb` in the text cannot be told apart from a colour. Re-read at every refresh, so a changed MOTD shows within `snapshot.refresh_ticks` | Unresolved until the first refresh. An empty MOTD gives an empty text | `&6Soulshale &7Server` |
| `%server_motd_plain%` | - | snapshot | The same without codes | as `%server_motd%` | `Soulshale Server` |
| `%server_protocol%` | - | snapshot | The server's protocol number (`server::version()`, else `network::protocol_version`) | Unresolved until it could be read | `779` |
| `%server_version%` (alias `%server_version_name%`) | - | snapshot | The game version name. `[server] version_name` wins when set, else the game version the server reports (`server::version()`), else the table of verified protocol numbers (`KNOWN_VERSIONS`) | `unknown` when nothing is known | `26.4.1` |
| `%server_game_version%` | - | snapshot | The Minecraft version the server reports; unlike `%server_version%` the `version_name` override does not change it | Unresolved until the first refresh | `26.4.1` |
| `%server_name%` (alias `%server_software%`) | - | snapshot | The server software | as `%server_game_version%` | `Soulshale` |
| `%server_software_version%` | - | snapshot | The version of the server software | as `%server_game_version%` | `0.1.0-beta.38` |
| `%server_uptime%` | - | live | `1d 2h 3m 4s`, measured from when this plugin started | Always resolves | `1d 1h 1m 1s` |
| `%server_uptime_seconds%` | - | live | The same in whole seconds | Always resolves | `90061` |
| `%server_uptime_ms%` | - | live | The same in milliseconds | Always resolves | `90061000` |
| `%server_started%` | - | join | The moment this plugin started, formatted | Always resolves | `2026-12-21 16:58:59` |
| `%server_started_ms%` | - | join | The same, epoch milliseconds | Always resolves | `1797872339000` |
| `%server_time%` | - | live | Now, in `format.date_format` | Always resolves | `2026-12-22 18:00:00` |
| `%server_time_<pattern>%` | - | live | Now with a pattern (at most 1024 bytes). `%server_time_HH:mm%` gives `18:00`. `%server_time_dd.MM.yyyy%` gives `22.12.2026` | Unresolved for a pattern over 256 bytes. Any other text is formatted as a pattern (letters without a token print themselves) | `18:00` |

The memory and CPU placeholders are read once per refresh (`snapshot.refresh_ticks`) with one `server::resources()` call, never while a placeholder resolves, and need Soulshale beta.39 or newer. Every reading may be missing: a missing one leaves the placeholder as written, like every other unresolved placeholder (there is no `N/A` option; use `%changeoutput_...%` or the `--null` flag of `/papi parse` for a fallback). The average and maximum MSPT already exist as `%server_mspt%` (last 100 ticks) and `%server_mspt_mean%` / `%server_mspt_max%` (with `_1m` or `_5m`). The new version, MOTD, display name, list name and handshake host placeholders need Soulshale beta.38 or newer. The window placeholders are read once per refresh (`snapshot.refresh_ticks`) with two `tick_window` calls (1200 and 6000 ticks), never while a placeholder resolves; the minute window of a server that started less than a minute ago is unresolved rather than a shorter average. `%server_tps%` and `%server_mspt%` keep their 100-tick figures. The colour thresholds are constants in `src/expansions/game/server.rs`. "Uptime" and "started" are the age of
this plugin, not of the server process.

Not available: `unique_joins`, `has_whitelist`, `ram_*` (use the `memory_*` placeholders above), `total_chunks`, `total_entities`, `total_living_entities`, `tps_15` (the longest window the host keeps is five minutes, see `tps_5m`), `countdown_<pattern>_<time>`.

## world

Author `soulshale`, version `1.0.2`, persistent. 31 placeholders. Most take a world as the last parameter.
Without one they use the world of the player the text is for, so `%world_players%` equals `%world_players_$%`.
`$` means the local (player's) world. Wrap a name that contains `_` in stars: `%world_time_*Welt_Nether*%`.
The stars are optional when the name is the whole rest of the placeholder (`%world_name_Welt_Nether%` works).

Every row below has the same Age: `snapshot`. A row marked "world" resolves without a player when a world is
named, and needs a player (to know "own world") when none is named.

| Placeholder | Needs | Returns | Missing / unknown | Example |
|---|---|---|---|---|
| `%world_name%` | player | Name of the player's world (also when the world list lacks it) | Unresolved without a player or when the player's world is unknown | `World` |
| `%world_name_<world>%` | - | The world's name as spelled (fixes the case) | Unresolved for an unknown world | `%world_name_world%` gives `World` |
| `%world_total%` | - | Number of worlds in the world list | Always resolves | `3` |
| `%world_list%` | - | Names joined by `, ` | Always resolves (empty before the first refresh) | `World, Welt_Nether, Überwelt` |
| `%world_exists_<world>%` | - | yes/no word: the world is known | An unknown world gives `no`; an empty name is unresolved | `yes` |
| `%world_loaded_<world>%` | - | yes/no word: the world is loaded | An unknown world gives `no` | `no` |
| `%world_time%` | world | Time of day in ticks (own world) | Unresolved without a player | `6000` |
| `%world_time_<world>%` | world | Time of day of the named world | Unresolved for an unknown world | `%world_time_*Welt_Nether*%` gives `18000` |
| `%world_ticks%` | world | Same as `%world_time%` | as `%world_time%` | `6000` |
| `%world_ticks_<world>%` | world | Same as `%world_time_<world>%`. Use it for a world named `24` or `12` | as `%world_time_<world>%` | `6000` |
| `%world_time_24%` | world | `HH:mm`, tick 0 is 06:00 | as `%world_time%` | `12:00` |
| `%world_time_24_<world>%` | world | The same for the named world | as `%world_time_<world>%` | `12:00` |
| `%world_time_12%` | world | `h:mm AM/PM` | as `%world_time%` | `12:00 PM` |
| `%world_time_12_<world>%` | world | The same for the named world | as `%world_time_<world>%` | `%world_time_12_*Welt_Nether*%` gives `12:00 AM` |
| `%world_timein12_<world>%` | world | Same as `%world_time_12_<world>%`. `%world_timein12%` (no world) is also accepted | as `%world_time_<world>%` | `12:00 PM` |
| `%world_players%` | world | Players in the world | Unresolved without a player | `1` |
| `%world_players_<world>%` | world | Players in the named world | Unresolved for an unknown world | `%world_players_World%` gives `1` |
| `%world_weather%` | world | `clear`, `rain` or `thunder` | Unresolved without a player | `rain` |
| `%world_weather_<world>%` | world | The same for the named world | Unresolved for an unknown world | `thunder` |
| `%world_raining%` | world | yes/no word | Unresolved without a player | `yes` |
| `%world_raining_<world>%` | world | yes/no word for the named world | Unresolved for an unknown world | `yes` |
| `%world_thunder%` | world | yes/no word: thundering | Unresolved without a player | `no` |
| `%world_thunder_<world>%` | world | yes/no word for the named world | Unresolved for an unknown world | `yes` |
| `%world_environment%` | world | `normal`, `nether`, `the_end` or `custom` | Unresolved without a player | `normal` |
| `%world_environment_<world>%` | world | The same for the named world | Unresolved for an unknown world | `nether` |
| `%world_dimension%` | world | Dimension key | Unresolved without a player | `minecraft:overworld` |
| `%world_dimension_<world>%` | world | The same for the named world | Unresolved for an unknown world | `minecraft:the_nether` |
| `%world_is_day%` | world | yes/no word: time of day is ticks 0 to 11999 | Unresolved without a player | `yes` |
| `%world_is_day_<world>%` | world | The same for the named world | Unresolved for an unknown world | `yes` |
| `%world_is_night%` | world | yes/no word: ticks 12000 to 23999 | Unresolved without a player | `no` |
| `%world_is_night_<world>%` | world | The same for the named world | Unresolved for an unknown world | `%world_is_night_*Welt_Nether*%` gives `yes` |

Notes:

* The keywords `time_24` and `time_12` win over a world of the same name; reach such a world with
  `%world_ticks_24%`.
* The world list holds the worlds the refresh task found. Names are found by themselves for `world`,
  `world_nether` and `world_the_end` (based on `level-name`) and for the names in `snapshot.world_names`.
* A world that is not loaded still answers from its last known data.

Not available: `biome`, `nearbyEntities`, `seed`, `sealevel`, `canpvp`, `animalallowed`, `monsterallowed`,
`difficulty`, `haspermission`, `playerexist`, `isgamerule`, `recentjoin`, `recentquit`, `totalbalance`,
`players_<group>_<world>` (no cross-thread world queries for these; group and balance data belong to the
permissions and economy plugins).

## time

The current date and time. Needs no player, all rows are `live`, all always resolve (except for patterns, see
the last rows). Author `soulshale`, version `1.0.2`, persistent. 16 placeholders. Uses
`format.utc_offset_minutes`.

| Placeholder | Returns | Example (at 2026-12-22 18:00:00, offset +00:00) |
|---|---|---|
| `%time_now%` | Now in `format.date_format` | `2026-12-22 18:00:00` |
| `%time_date%` | `yyyy-MM-dd` | `2026-12-22` |
| `%time_clock%` | `HH:mm:ss` | `18:00:00` |
| `%time_year%` | Four-digit year | `2026` |
| `%time_month%` | Month, two digits | `12` |
| `%time_day%` | Day of month, two digits | `22` |
| `%time_hour%` | Hour 00 to 23 | `18` |
| `%time_minute%` | Minute, two digits | `00` |
| `%time_second%` | Second, two digits | `00` |
| `%time_weekday%` | `Mon` to `Sun` | `Tue` |
| `%time_unix%` | Epoch seconds | `1797962400` |
| `%time_millis%` | Epoch milliseconds | `1797962400000` |
| `%time_offset%` | The configured offset as `+HH:mm` / `-HH:mm` | `+00:00` (`+02:00` for 120) |
| `%time_utc%` | Now in UTC, with `format.date_format` | `2026-12-22 18:00:00` |
| `%time_utc_<pattern>%` | Now in UTC with a pattern. Unresolved if the pattern has no date token | `%time_utc_HH:mm%` gives `18:00` |
| `%time_<pattern>%` | Now with a pattern. Case matters (`MM` month, `mm` minute) | `%time_dd.MM.yyyy%` gives `22.12.2026` |

Pattern rules: a pattern is at most 1024 bytes (also for `%server_time_<pattern>%`) and needs at least one date
token (`y M d E H m s S`) or quoted text, so a typo such as `%time_qrz%` stays unresolved. The fixed keywords
(`now`, `date`, ...) win over a pattern of the same name. A pattern may contain `_`:
`%time_'Day'_dd%` gives `Day_22`. Month names (`MMM`) and weekday names (`EEE`) are English.
