# Placeholder index

Every placeholder namespace that works with Soulshale Placeholders: the 17 built-in ones, and the ones other
plugins provide through the Soulshale host (`perms` and `luckperms` of `soulshale-perms`). This page is the
entry point; the full tables (syntax, parameters, return value, missing behaviour, example) are in
`docs/ref/`. Related pages: [README](../README.md), [commands](ref/commands.md),
[comparison with PlaceholderAPI](PLACEHOLDERAPI-COMPARISON.md).

## How a placeholder is written

* `%namespace_params%` and `{namespace_params}`. The text up to the first `_` is the namespace (case ignored);
  the rest is the parameters (case kept). `%player_name%` asks the `player` expansion for `name`.
* A placeholder cannot contain white space as you type it. Placeholders can be nested
  (`%math_{player_ping}*2%`), escaped (`\%`, `\{`, `\}`) and are limited by `general.max_depth`.
  See [README](../README.md#nested-placeholders-and-escapes).
* A placeholder nobody resolves stays exactly as written. An empty answer replaces it with nothing.

## The 17 built-in namespaces

"Count" is the number of entries `/papi info <namespace>` lists (what is documented in the section). The
`custom` namespace is built from your config, so its count is 0 until you add entries.

| Namespace | Purpose | Count | Reference |
|---|---|---|---|
| `player` | The player the text is for: name, UUID, ping, game mode, world, position, facing, op state, locale, join and session times | 53 | [ref/game.md#player](ref/game.md#player) |
| `server` | Players online, slots, TPS, MSPT, tick counter, uptime, server time | 17 | [ref/game.md#server](ref/game.md#server) |
| `world` | World list; per-world time, weather, environment, day or night, player count | 31 | [ref/game.md#world](ref/game.md#world) |
| `time` | Current date and time parts, Unix time, custom date patterns | 16 | [ref/game.md#time](ref/game.md#time) |
| `math` | Expressions with operators, functions, precision and rounding modes | 3 | [ref/util.md#math](ref/util.md#math) |
| `formatter` | Number formats, shortening, durations, clock, roman and ordinal numbers, text case, replace, substring | 20 | [ref/util.md#formatter](ref/util.md#formatter) |
| `string` | Length, substring, replace, contains, index, count, trim, pad, repeat, split | 17 | [ref/util.md#string](ref/util.md#string) |
| `progress` | Coloured progress bars, percent and fraction | 7 | [ref/util.md#progress](ref/util.md#progress) |
| `changeoutput` | If-then-else on a comparison (equals, contains, numbers, ranges) | 2 | [ref/util.md#changeoutput](ref/util.md#changeoutput) |
| `random` | Random integers, decimals, list items and chance | 4 | [ref/util.md#random](ref/util.md#random) |
| `custom` | Placeholders you define in `config.toml` (`static`, `format`, `list`, `animation`, `conditional`, `map`) | 0 (your entries) | [ref/data.md#custom-placeholders-from-the-config](ref/data.md#custom-placeholders-from-the-config) |
| `parseother` | A placeholder resolved for another online player | 3 | [ref/data.md#parseother-another-players-value](ref/data.md#parseother-another-players-value) |
| `playerlist` | Lists, counts and entries of online players, with filters and sorting | 4 | [ref/data.md#playerlist-online-players](ref/data.md#playerlist-online-players) |
| `rel` | Relational placeholders for two players | 9 | [ref/data.md#rel-two-players](ref/data.md#rel-two-players) |
| `groups` | Primary group, prefix, suffix, meta and groups from a groups provider (optional) | 12 | [ref/services.md#groups-contract-groups-for-example-soulshale-perms](ref/services.md#groups-contract-groups-for-example-soulshale-perms) |
| `economy` | Balance, currency and account from an economy provider (optional) | 14 | [ref/services.md#economy-contract-economy](ref/services.md#economy-contract-economy) |
| `service` | Diagnostics: which plugin provides which contract | 17 | [ref/services.md#service-diagnostics](ref/services.md#service-diagnostics) |

In total 229 listed placeholders plus whatever you define in `custom`. The `/papi info` command prints at most
50 lines per namespace (so `player` shows 50 and "... and 3 more"); the reference pages list all of them.

Which namespaces need what:

| Need | Namespaces |
|---|---|
| Nothing | `server`, `world` (when a world is named), `time`, `math`, `formatter`, `string`, `progress`, `changeoutput`, `random`, `service`, `parseother` (the target is named inside), `playerlist` (most types), `custom` (unless its text uses player placeholders) |
| An online player | `player` (except `online` and `ping_<player>`), `world` (when no world is named), `groups` and `economy` (the player forms) |
| Two online players | `rel` |
| An optional provider | `groups` (a groups provider, for example `soulshale-perms`), `economy` (an economy provider) |
| A value from the snapshot (age up to `snapshot.refresh_ticks`) | `player`, `server`, `world`, `playerlist`, `rel`; `parseother` and `custom` inherit the age of what they read |

## Namespaces other plugins provide

These are not part of this plugin. `soulshale-perms` registers them with the Soulshale host, so the host
answers `%perms_...%` and `%luckperms_...%` for any plugin that asks, with or without Soulshale Placeholders
installed. With Soulshale Placeholders installed they also work inside nested placeholders
(`%math_{perms_meta_level}*2%`) and show up in `/papi list`. `soulshale-perms` never depends on this plugin.

Rules for both namespaces (from `soulshale-perms`): they need an online player (server-wide calls and offline
players are unresolved); names are case-insensitive; a parameter string over 256 bytes is unresolved; an unknown
name or an empty argument is unresolved. Prefixes and suffixes are returned as raw `&` text (cleaned like in
chat); the consumer translates the codes. Booleans are the words `true` and `false` (not the configured
`format.true_text`).

### `perms` (7 placeholders)

| Placeholder | Returns |
|---|---|
| `%perms_prefix%` | The player's prefix; empty if none |
| `%perms_suffix%` | The player's suffix; empty if none |
| `%perms_group%` | The primary group |
| `%perms_primary_group%` | The primary group (same as `group`) |
| `%perms_groups%` | All groups of the player joined with `, ` |
| `%perms_meta_<key>%` | The meta value of the key (everything after the first `meta_`, so `meta_my_key` is the key `my_key`); empty if unset; an empty key is unresolved |
| `%perms_has_<node>%` | `true` only when the permission check grants the node; a wildcard such as `a.*` is a literal node |

### `luckperms` (28 placeholders)

Follows the names of the LuckPerms PlaceholderAPI expansion. It is registered only when
`integration.luckperms_placeholders` is true in `soulshale-perms` (default true). A missing value (no prefix,
unset meta, a group or track that does not exist) is an empty text, not an unresolved placeholder. Lists are
joined with `, `. Expiry times use the permissions plugin's duration format (two units at most, such as
`1d2h`); group and track names are lower case. The only context keys are `server`, `world` and `gamemode`.

| Placeholder | Returns |
|---|---|
| `%luckperms_prefix%` | The player's prefix |
| `%luckperms_suffix%` | The player's suffix |
| `%luckperms_primary_group_name%` | The primary group |
| `%luckperms_groups%` | All groups, `, ` joined |
| `%luckperms_inherited_groups%` | The groups that are not direct memberships, `, ` joined |
| `%luckperms_highest_group_by_weight%` | The group with the highest weight (ties: first name) |
| `%luckperms_lowest_group_by_weight%` | The group with the lowest weight |
| `%luckperms_prefix_element_<element>%` | One element of the prefix stacking: `highest`, `lowest`, `highest_own`, `lowest_own`, `highest_inherited`, `lowest_inherited`, `highest_on_track_<track>`, `lowest_on_track_<track>`, `highest_not_on_track_<track>`, `lowest_not_on_track_<track>`; an unknown element is unresolved, one with no candidate is empty |
| `%luckperms_suffix_element_<element>%` | The same for suffixes |
| `%luckperms_meta_<key>%` | Meta value; empty if unset |
| `%luckperms_context_<key>%` | A context value: `server`, `world` or `gamemode`; other keys give an empty text |
| `%luckperms_has_permission_<node>%` | `true` if the player itself has the exact node set to true (wildcards are not expanded) |
| `%luckperms_inherits_permission_<node>%` | `true` if the exact node is granted by the player or an inherited group |
| `%luckperms_check_permission_<node>%` | `true` when the permission check grants the node |
| `%luckperms_in_group_<group>%` | `true` if the player is a direct member of the group (the default group counts) |
| `%luckperms_inherits_group_<group>%` | `true` if the group is among the player's groups (direct or inherited) |
| `%luckperms_has_groups_on_track_<track>%` | `true` if the player has any group of the track |
| `%luckperms_on_track_<track>%` | `true` if the primary group is on the track |
| `%luckperms_current_group_on_track_<track>%` | The player's highest group on the track |
| `%luckperms_next_group_on_track_<track>%` | The next group up the track; empty at the end or if none |
| `%luckperms_previous_group_on_track_<track>%` | The next group down the track; empty at the start or if none |
| `%luckperms_first_group_on_tracks_<tracks>%` | A comma separated list of tracks: the lowest group of the first track that has one |
| `%luckperms_last_group_on_tracks_<tracks>%` | The highest group of the last track that has one |
| `%luckperms_inherited_expiry_time_<node>%` | Time left of a temporary granted node (own or inherited); empty if permanent or not granted |
| `%luckperms_expiry_time_<node>%` | Time left of a temporary node set on the player itself |
| `%luckperms_group_expiry_time_<group>%` | Time left of the player's temporary membership of the group; empty if permanent |
| `%luckperms_group_prefix_<group>%` | A group's prefix, resolved through its parents |
| `%luckperms_group_suffix_<group>%` | A group's suffix |

Not offered: `group_meta_<group>_<key>` (a group name may contain `_`, which makes the split ambiguous).
For the exact value rules read the README of `soulshale-perms`.

If you want these through the built-in `groups` expansion instead, `%groups_prefix%`, `%groups_primary%`,
`%groups_meta_<key>%` and the others (see [ref/services.md](ref/services.md)) read the same data through the
Soulshale groups contract and work with any groups provider, not only `soulshale-perms`.

## Add your own placeholders

There are three ways:

1. **In the config, no code.** Add `[[custom.placeholder]]` entries to `config.toml` and run `/papi reload`.
   They become `%custom_<id>%`. Six kinds: `static`, `format`, `list`, `animation`, `conditional`, `map`. One
   complete, tested example for each is in [ref/data.md](ref/data.md#custom-placeholders-from-the-config) and the
   keys are in the [README](../README.md#custom-placeholders).
2. **In another plugin.** Register a namespace with the host. It works for every plugin that resolves
   placeholders through the host, and inside nested placeholders of this plugin, with or without Soulshale
   Placeholders installed:

   ```rust
   use soulshale_plugin::services::{self, ServicePriority};
   use soulshale_plugin::Uuid;

   // Register `%shop_<params>%`. `None` means "not mine": the text stays as written.
   services::register_placeholders("shop", ServicePriority::Normal, |player: Option<Uuid>, params: &str| {
       match params {
           "name" => Some("Soulshale Shop".to_owned()),
           _ => None,
       }
   })?;
   ```

   `Some("")` replaces the placeholder with nothing; `None` leaves it. The `Expansion` trait of this plugin is internal: other plugins do not link it.
3. **A new built-in expansion** (a change to this plugin): implement `Expansion` in `src/expansions/` and add it
   to the `all` function of its group. This is a code change, not a configuration.

Disable a namespace you do not want (so another plugin may provide it) with `expansions.disabled` in
`config.toml`.
