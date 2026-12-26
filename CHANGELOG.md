# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [1.0.3] - unreleased

Needs Soulshale beta.39 or newer; built against beta.40 (SDK tag `v0.1.0-beta.40+mc26.4.1`).

### Added

- Memory and CPU use of the server process from the host's `server::resources()` (read once per snapshot refresh): `%server_memory_used%`, `%server_memory_limit%` (bytes), `%server_memory_used_formatted%`, `%server_memory_limit_formatted%` (binary units, for example `1.50 GiB`), `%server_memory_percent%`, `%server_cpu_used%`, `%server_cpu_max%` (cores) and `%server_cpu_percent%`. A reading the platform does not report, a missing or zero memory limit and a zero core count leave the placeholder unresolved. The average and maximum MSPT already exist as `%server_mspt%` and `%server_mspt_mean%` / `%server_mspt_max%`.

## [1.0.2] - 2026-12-24

Needs Soulshale beta.38 or newer; built against beta.38 (SDK tag `v0.1.0-beta.38+mc26.4.1`).

### Added

- Tick windows from the host's `tick_window` (read once per snapshot refresh): `%server_tps_1m%` and `%server_tps_5m%` (last 1200 and 6000 ticks) and `%server_mspt_mean%`, `%server_mspt_median%`, `%server_mspt_p95%`, `%server_mspt_min%`, `%server_mspt_max%` (the minute by default; add `_1m` or `_5m`). Coloured variants with `_colored` use the thresholds of `%server_tps_colored%` and `%server_mspt_colored%`. A window is unresolved until that many ticks ran, when the read fails, or for a broken figure.
- `%player_listname%` (alias `%player_list_name%`) and `%player_listname_plain%`: the tab list name from `Player::list_name`.
- `%player_handshake_host%`: the host the client typed, from the login event (`LoginEvent::handshake_host`), kept until the player leaves.

### Fixed

- `%player_handshake_host%`: the host is client-controlled, so control characters, `&` and `§` are dropped and it is cut at 255 characters; a flood of logins that never join no longer keeps a real login out of the pending list (the oldest entry is dropped instead of the new one).
- The `%math_<precision>:<mode>_<expression>%` entry in `/papi info math` now matches the documentation.
- `docs/PLACEHOLDERAPI-COMPARISON.md` no longer says the MOTD, name and version never resolve.

### Changed

- The version shown by the built-in `player`, `server`, `world` and `time` expansions follows the crate version.

## [1.0.1] - 2026-12-23

Needs Soulshale beta.37 or newer; built against beta.37 (SDK tag `v0.1.0-beta.37+mc26.4.1`).

### Added

- `%server_motd%` (with `&` codes) and `%server_motd_plain%`: the server list text from `server::motd()`. They resolved never before.
- `%server_game_version%`, `%server_name%` (alias `%server_software%`) and `%server_software_version%` from `server::version()`.
- `%player_displayname_plain%` (alias `%player_display_name_plain%`).

### Changed

- `%server_version%` / `%server_version_name%` now use the game version the server reports; the `[server] version_name` override still wins, and the table of verified protocol numbers is the fallback. `%server_protocol%` comes from the same call.
- `%player_displayname%` is now the real chat display name with `&` codes (it was the player name). Without a plugin that sets display names it still equals the name.
- `%server_mspt%` is documented as the average over the last 100 ticks, which is what the host reports.

## [1.0.0] - 2026-12-22

### Fixed

- Toggling a namespace from several threads could leave the host registration out of step with the expansion state; the host is now reconciled so that its final state always matches the registry, without blocking.
- A player's task could be started twice at once (join and refresh, respawn and refresh); the second start lost the handle of the first, which then ran for ever. The replaced task is now cancelled, a task started for a player who already left is cancelled, and tasks of players that are no longer online are ended by the refresh.
- A live value that failed to read stayed in the snapshot for ever. It is now kept for one period only; after a second failure in a row the placeholder is unresolved again.
- A host that refused to register a namespace was still counted as attached, so the namespace was never retried. It is now retried at the next change of the registry (once per change, no retry loop), and a bridge that changes the registry on every call can no longer keep the reconcile running for ever.
- The date formatter was quadratic for long runs of equal pattern characters; it is now linear, and the pattern limit of `%time_...%` and `%server_time_...%` is 1024 bytes (was 256).

### Changed

- Statistic names are normalized: the dotted spelling `minecraft.custom:minecraft.play_time` (verified against a live server) is canonical and the default of `snapshot.statistics`; the colon spelling `minecraft:custom:minecraft:jump` is converted to it in the config and in `%player_statistic_<name>%`, and both spellings collapse into one entry. Names are limited to 64 bytes.

### Fixed

- `%player_held_item%` and `%player_held_item_amount%` answer `minecraft:air` and `0` for an empty hand instead of staying unresolved.

### Added

- Player values that need the player's owner: `%player_health%`, `health_rounded`, `max_health`, `food_level`,
  `saturation`, `level`, `exp`, `total_exp`, `current_exp`, `exp_to_level`, `exp_progress`, `air`, `fire_ticks`,
  `is_flying`, `is_sneaking`, `is_sprinting`, `held_item_slot`, `held_item`, `held_item_amount`,
  `statistic_<name>`, `playtime` and `playtime_formatted`. One task per player on the player's owner copies them
  every `snapshot.player_refresh_ticks` ticks; `snapshot.statistics` lists the statistics that may be read
  (at most 32).
- Placeholder engine for `%identifier_params%` and `{identifier_params}`, with nested
  placeholders (`%math_{player_level}*2%`), escapes (`\%`, `\{`, `\}`), a depth limit
  (`general.max_depth`) and an output limit (`general.max_output_chars`).
- A registry of expansions with metadata, enable, disable and unregister.
- Bridge to the Soulshale host: every enabled namespace is registered with the host's placeholder
  service, and namespaces of other plugins (`perms`, ...) are asked from the host, so
  they also work inside nested placeholders.
- 17 built-in expansions: `player`, `server`, `world`, `time`, `math`, `formatter`, `string`,
  `progress`, `changeoutput`, `random`, `custom`, `parseother`, `playerlist`, `rel`, `groups`,
  `economy` and `service`.
- Relational placeholders (`%rel_...%`) for two players.
- Config-defined placeholders (`%custom_<id>%`) of the kinds `static`, `format`, `list`,
  `animation`, `conditional` and `map`.
- Optional integration: the `groups` and `economy` expansions answer when a groups or
  economy provider (for example `soulshale-perms`) is installed, and stay silent otherwise.
- `/papi` (alias `/placeholderapi`) with help, version, list, info, parse, bcparse, parserel,
  reload, enable, disable, unregister, dump and debug, in English and German, with one permission
  node per subcommand.
- Snapshot of player and server data, refreshed every `snapshot.refresh_ticks` ticks on the global
  owner.
- `%server_protocol%`, `%server_version%` (alias `%server_version_name%`) and the `[server] version_name` override. The name comes from a table of verified protocol numbers, since the SDK has no version getter.
- Text API for the plugin's own code: `parse`, `parse_bracket`, `parse_all`, `parse_relational`
  and `contains`.
- Complete documentation: `docs/PLACEHOLDERS.md` (index of all 17 namespaces plus `perms` of
  `soulshale-perms`), `docs/PLACEHOLDERAPI-COMPARISON.md` (feature-by-feature comparison with PlaceholderAPI),
  rewritten reference pages in `docs/ref/` (every placeholder with syntax, parameters, return value, missing
  behaviour and example; every `/papi` subcommand with node, console behaviour, example output and messages) and
  a README with every config key (type, default, range) and one tested `[[custom.placeholder]]` example per kind.
- Unit tests `doc_examples` that run the documented `[[custom.placeholder]]` examples through the real
  config reader and the `custom` expansion.
- Reference documentation in `docs/ref/` and a release workflow that packs the `.soul` for Linux,
  Windows and macOS.

### Fixed (documentation)

- `format.utc_offset_minutes` is documented with its real range, -720 to 840 (the README said -1080 to 1080).
- Removed the claim that an `animation` namespace exists in the util group; animations live in `custom`.
- The `%` operator of `math` can only be written in the bracket form (`{math_-10%4}`), because a `%` ends a
  `%...%` placeholder; documented. Likewise, a typed placeholder holds no white space, so text with spaces needs a
  nested value or `<space>`; `changeoutput` has no `<space>` / `<underscore>` aliases.
- Example outputs were recomputed with the real functions; `%player_ping_<player>%` had a placeholder as its
  example output.
- Documented the forms that `/papi info` does not list (`formatter` `time_<unit>_<n>` and `clock_<unit>_<n>`,
  `custom` `_size`, `_random` and `_frame`, `world` `timein12`), the `colors` and `description` keys of `custom`
  and the default interval of 1000 ms.

### Known limits

- Verified so far on a local test server with one fake player (commands, parsing, nesting and the
  optional `soulshale-perms` integration). Not yet tested on a server with several real players.
- Health, food, XP, statistics, the MOTD and other values that need cross-thread access are not
  available.
- The host has no wildcard expansion: `soulshale-placeholders.*` needs a permissions plugin that
  expands wildcards.
- Not cloned from PlaceholderAPI: eCloud, `/papi register`, jar expansions and the `javascript`
  expansion.
