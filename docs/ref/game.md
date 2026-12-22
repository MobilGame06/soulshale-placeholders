# Game expansions: `player`, `server`, `world`, `time`

These four expansions read only the snapshot (refreshed about every second by the plugin), never the server,
so they answer on any thread. Rules for all of them:

* Fixed keywords are case-insensitive (`%player_NAME%`). World and player names keep their case; they are
  matched ignoring ASCII case, and a world prints as the world spells it.
* A placeholder that needs a player does not resolve (the text stays) when no player is given or the player is
  offline. The one exception is `%player_online%`.
* Unknown keywords, trailing underscores (`%world_players_%`) and unknown worlds do not resolve.
* Booleans use the configured words (`format.true_text` / `format.false_text`, default `yes` / `no`).
* Values are plain text. Colours appear only where marked (legacy `&` codes).
* Dates use `format.date_format` and `format.utc_offset_minutes`. Patterns follow the plugin's date formatter:
  `yyyy yy MMM MM M dd d EEE HH H mm ss SSS`, text in `'quotes'` is literal.

## player

Needs a player in the snapshot unless stated.

| Placeholder | Returns | Example |
|---|---|---|
| `%player_name%` | name | `Steve` |
| `%player_displayname%` (`display_name`) | chat name; equals the name, the SDK has no display name getter | `Steve` |
| `%player_uuid%` | UUID with hyphens | `00000000-0000-0000-0000-000000000001` |
| `%player_online%` | whether the player is online (works for an offline UUID) | `yes` |
| `%player_ping%` | latency in ms | `42` |
| `%player_ping_<player>%` | ping of another online player, by name; needs no own player | `%player_ping_Alex%` |
| `%player_colored_ping%` | ping with `&` colour: `&a` up to 75, `&e` up to 150, else `&c` | `&a42` |
| `%player_gamemode%` | lower-case mode name | `creative` |
| `%player_gamemode_id%` | 0 survival, 1 creative, 2 adventure, 3 spectator | `1` |
| `%player_world%` | world name | `World` |
| `%player_world_type%` | `normal`, `nether`, `the_end`, `custom` | `normal` |
| `%player_dimension%` | dimension key | `minecraft:overworld` |
| `%player_x%` `%player_y%` `%player_z%` (`blockx` ...) | block coordinate (rounded down) | `10` |
| `%player_x_rounded%` ... | nearest integer | `11` |
| `%player_x_exact%` ... | exact value with `format.number_decimals` decimals | `10.70` |
| `%player_yaw%` `%player_pitch%` | angles with `format.number_decimals` decimals | `90.00` |
| `%player_direction%` (`facing`) | 8-way facing from the yaw | `North East` |
| `%player_direction_short%` | `S SW W NW N NE E SE` | `NE` |
| `%player_direction_xz%` | 4-way with axis, like PlaceholderAPI | `North (-Z)` |
| `%player_is_op%` `%player_op_level%` | operator flag, level 0 to 4 | `yes`, `4` |
| `%player_is_alive%` `%player_is_spectator%` | booleans | `yes` |
| `%player_locale%` | client language as reported | `de_de` |
| `%player_locale_short%` `%player_locale_country%` | `de`, `DE` | |
| `%player_has_played_before%` | first join was before this session (more than 60 s ago); unknown when the first join is unknown | `yes` |
| `%player_first_played%` `%player_last_played%` | epoch ms | |
| `%player_first_played_formatted%` (`first_join_date`, `first_join`) | formatted date | `2023-11-14 22:13:20` |
| `%player_last_played_formatted%` (`last_join_date`, `last_join`) | formatted date of the previous session's save | |
| `%player_join_time%` `%player_join_ms%` | when this session began (formatted, epoch ms) | |
| `%player_session_time%` | session length as `1h 2m 5s` | |
| `%player_session_seconds%` `%player_session_minutes%` `%player_session_ms%` | session length | |
| `%player_time%` | time of day (ticks) of the player's world | `6000` |
| `%player_world_time_24%` `%player_world_time_12%` | clock of the player's world (tick 0 is 06:00) | `12:00`, `12:00 PM` |

Not available (the SDK gives no cross-thread access): health, max health, food, saturation, XP and level, air,
flying/sneaking/sprinting/sleeping, armor and held items, potion effects, biome, light level, bed and compass
position, IP address, client brand, whitelist and ban state, total playtime and statistics, `has_permission`
(use the permissions plugin's namespace), `custom_name`, `list_name`.

## server

Needs no player.

| Placeholder | Returns | Example |
|---|---|---|
| `%server_online%` | players online | `2` |
| `%server_online_<world>%` | players in a world | `%server_online_*Welt_Nether*%` |
| `%server_max_players%` | slot limit | `20` |
| `%server_tps%` | ticks per second, capped at the tick rate (20 when unknown) | `19.88` |
| `%server_tps_colored%` | with `&` colour: `&a` from 18, `&e` from 15, else `&c` | `&a19.88` |
| `%server_mspt%` | milliseconds per tick | `12.35` |
| `%server_mspt_colored%` | `&a` up to 40, `&e` up to 50, else `&c` | `&a12.35` |
| `%server_tick%` `%server_tick_rate%` | tick counter, target ticks per second | `123456`, `20.00` |
| `%server_motd%` | MOTD; only when the host provides it (currently never) | |
| `%server_uptime%` | `1d 2h 3m 4s`, measured from when this plugin started | `1d 1h 1m 1s` |
| `%server_uptime_seconds%` `%server_uptime_ms%` | same in seconds / ms | |
| `%server_started%` `%server_started_ms%` | start moment (formatted / epoch ms) | |
| `%server_time%` | now in `format.date_format` | `2026-12-22 18:00:00` |
| `%server_time_<pattern>%` | now with a pattern | `%server_time_HH:mm%` |

TPS, MSPT and the tick counter do not resolve before the first refresh and when the value is not a finite
non-negative number. The colour thresholds are constants in `src/expansions/game/server.rs`.

Not available: `name`, `version` (no SDK getter), `unique_joins`, `has_whitelist`, `ram_*` (no process memory
API), `total_chunks`, `total_entities`, `total_living_entities`, `tps_1`/`tps_5`/`tps_15` (the SDK reports one
current value, not averages), `countdown_<pattern>_<time>`.

## world

Most placeholders take a world as the last parameter. Without one they use the player's own world, so
`%world_players%` equals `%world_players_$%`. Wrap names with `_` in stars: `%world_time_*Welt_Nether*%`.

| Placeholder | Returns | Example |
|---|---|---|
| `%world_total%` | number of worlds | `3` |
| `%world_list%` | names joined by `, ` | `World, Welt_Nether` |
| `%world_name%` | name of the player's world | `World` |
| `%world_name_<world>%` | the world's name as spelled (case fix) | `World` |
| `%world_exists_<world>%` `%world_loaded_<world>%` | booleans (`no` for an unknown world) | `yes` |
| `%world_time[_<world>]%` (`ticks`) | time of day in ticks | `6000` |
| `%world_time_24[_<world>]%` | `HH:mm`, tick 0 is 06:00 | `12:00` |
| `%world_time_12[_<world>]%` (`timein12_<world>`) | `h:mm AM/PM` | `12:00 PM` |
| `%world_players[_<world>]%` | players in the world | `1` |
| `%world_weather[_<world>]%` | `clear`, `rain`, `thunder` | `rain` |
| `%world_raining[_<world>]%` `%world_thunder[_<world>]%` | booleans | `yes` |
| `%world_environment[_<world>]%` | `normal`, `nether`, `the_end`, `custom` | `nether` |
| `%world_dimension[_<world>]%` | dimension key | `minecraft:the_nether` |
| `%world_is_day[_<world>]%` `%world_is_night[_<world>]%` | day is ticks 0 to 11999 | `yes` |

The keywords `time_24` and `time_12` win over a world of the same name; reach such a world with `ticks_24`.
The world list holds the worlds the snapshot refresher reads (see `snapshot.world_names` in the config).

Not available: `biome`, `nearbyEntities`, `seed`, `sealevel`, `canpvp`, `animalallowed`, `monsterallowed`,
`difficulty`, `haspermission`, `playerexist`, `isgamerule`, `recentjoin`, `recentquit`, `totalbalance`,
`players_<group>_<world>` (no cross-thread world queries for these; group and balance data belong to the
permissions and economy plugins).

## time

Needs no player. Uses the configured offset.

| Placeholder | Returns | Example |
|---|---|---|
| `%time_now%` | now in `format.date_format` | `2026-12-22 18:00:00` |
| `%time_date%` `%time_clock%` | `yyyy-MM-dd`, `HH:mm:ss` | |
| `%time_year%` `month` `day` `hour` `minute` `second` | zero-padded parts | `12` |
| `%time_weekday%` | `Mon` to `Sun` | `Tue` |
| `%time_unix%` `%time_millis%` | epoch seconds / ms | |
| `%time_offset%` | the configured offset | `+02:00` |
| `%time_utc%` | now in UTC with the configured format | |
| `%time_utc_<pattern>%` | now in UTC with a pattern | |
| `%time_<pattern>%` | now with a pattern; case matters (`MM` month, `mm` minute) | `%time_dd.MM.yyyy%` |

A pattern is at most 256 bytes (also for `%server_time_<pattern>%`). It needs at least one date token (or quoted text), so `%time_qrz%` stays unresolved. Fixed keywords win
over patterns of the same name.
