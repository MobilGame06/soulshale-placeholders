# Soulshale Placeholders

A PlaceholderAPI for [Soulshale](https://github.com/hthoene/soulshale): a registry of expansions,
built-in placeholders, nested and relational placeholders, formatting, config-defined placeholders,
`/papi` commands and a text API. Optional everywhere: no plugin needs it and it needs no other plugin.

> Work in progress. This file is a skeleton; the sections below are filled in as the parts land.

## Install

Copy the built library and `plugin.toml` into the server's plugin folder. The defaults are written to
`plugins/soulshale-placeholders/config.toml` on the first start.

## Syntax

* `%identifier_params%` and `{identifier_params}`. The identifier is case-insensitive, the parameters keep
  their case. `%player%` is an identifier without parameters.
* An empty identifier or a space inside is not a placeholder (`100% sure` stays as it is). An unknown
  placeholder stays exactly as written.
* **Nesting:** placeholders inside the parameters are resolved first: `%math_{player_level}*2%`.
  `max_depth` (default 4) bounds the nesting and any expansion that refers to itself.
* **Escapes:** `\%`, `\{` and `\}` are literal characters.
* The output of one resolve is cut at `max_output_chars` (default 64 KiB).

## Configuration

See [`config.toml`](config.toml): `[general]`, `[format]`, `[snapshot]`, `[expansions]` and the
`[[custom.placeholder]]` array of tables.

## Expansions

_To be written with the expansion groups: game, util, data, services._

## Commands and permissions

_To be written with the commands._

## For plugin authors

Every enabled expansion registers its namespace with the host, so other plugins resolve our
placeholders through the host contract (`resolve_placeholders`, `placeholder`). Namespaces of other
plugins (`perms`, `luckperms`, `vault`, ...) also work inside nested placeholders.

## Limits

The host calls providers from any thread and reads no world, so values come from a snapshot that a task
refreshes (`[snapshot] refresh_ticks`). Health, food, XP, flying, sneaking, the held item and statistics
need the player's owner and are not available. The server's MOTD and version name have no getter.

## License

Apache-2.0.
