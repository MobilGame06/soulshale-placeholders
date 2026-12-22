# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Added

- Placeholder engine for `%identifier_params%` and `{identifier_params}`, with nested
  placeholders (`%math_{player_level}*2%`), escapes (`\%`, `\{`, `\}`), a depth limit
  (`general.max_depth`) and an output limit (`general.max_output_chars`).
- A registry of expansions with metadata, enable, disable and unregister.
- Bridge to the Soulshale host: every enabled namespace is registered with the host's placeholder
  service, and namespaces of other plugins (`perms`, `luckperms`, ...) are asked from the host, so
  they also work inside nested placeholders.
- 18 built-in expansions: `player`, `server`, `world`, `time`, `math`, `formatter`, `string`,
  `progress`, `changeoutput`, `random`, `custom`, `parseother`, `playerlist`, `rel`, `groups`,
  `economy`, `vault` and `service`.
- Relational placeholders (`%rel_...%`) for two players.
- Config-defined placeholders (`%custom_<id>%`) of the kinds `static`, `format`, `list`,
  `animation`, `conditional` and `map`.
- Optional integration: the `groups`, `economy` and `vault` expansions answer when a groups or
  economy provider (for example `soulshale-perms`) is installed, and stay silent otherwise.
- `/papi` (alias `/placeholderapi`) with help, version, list, info, parse, bcparse, parserel,
  reload, enable, disable, unregister, dump and debug, in English and German, with one permission
  node per subcommand.
- Snapshot of player and server data, refreshed every `snapshot.refresh_ticks` ticks on the global
  owner.
- Text API for the plugin's own code: `parse`, `parse_bracket`, `parse_all`, `parse_relational`
  and `contains`.
- Reference documentation in `docs/ref/` and a release workflow that packs the `.soul` for Linux,
  Windows and macOS.

### Known limits

- Verified so far on a local test server with one fake player (commands, parsing, nesting and the
  optional `soulshale-perms` integration). Not yet tested on a server with several real players.
- Health, food, XP, statistics, the MOTD and other values that need cross-thread access are not
  available.
- The host has no wildcard expansion: `soulshale-placeholders.*` needs a permissions plugin that
  expands wildcards.
- Not cloned from PlaceholderAPI: eCloud, `/papi register`, jar expansions and the `javascript`
  expansion.
