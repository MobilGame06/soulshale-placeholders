# Commands

`/papi` (alias `/placeholderapi`). Code: `src/commands/`. There are 13 command lines (12 subcommands plus `help`),
each with its own permission node. This page is the complete reference; there is no separate COMMANDS page.

* Messages follow the client language: German when the player's locale starts with `de`, English otherwise.
  The console and players whose language is not known yet use `general.language` (`en` or `de`).
* Every message starts with the prefix `[Placeholders]` except list lines, headers and detail lines. The
  examples below show the English text without colours.
* A subcommand the sender may not use is hidden: no tab completion, no usage, no feedback.
* The console can run every command. A player needs `soulshale-placeholders.command` (the root) plus the node of
  the subcommand. All nodes default to operators.
* Return value of a command: `1` on success, `0` when the command printed an error.

## Permission nodes

| Node | Used by | Default |
|---|---|---|
| `soulshale-placeholders.command` | the root: `/papi` and `/papi help` (every other command needs it too) | op |
| `soulshale-placeholders.version` | `/papi version` | op |
| `soulshale-placeholders.list` | `/papi list` | op |
| `soulshale-placeholders.info` | `/papi info` | op |
| `soulshale-placeholders.parse` | `/papi parse` | op |
| `soulshale-placeholders.bcparse` | `/papi bcparse` | op |
| `soulshale-placeholders.parserel` | `/papi parserel` | op |
| `soulshale-placeholders.reload` | `/papi reload` | op |
| `soulshale-placeholders.enable` | `/papi enable` | op |
| `soulshale-placeholders.disable` | `/papi disable` | op |
| `soulshale-placeholders.unregister` | `/papi unregister` | op |
| `soulshale-placeholders.dump` | `/papi dump` | op |
| `soulshale-placeholders.debug` | `/papi debug` | op |
| `soulshale-placeholders.admin` | registered as the name for "everything"; implies nothing by itself | op |

The Soulshale host does no wildcard expansion. To grant `soulshale-placeholders.*` you need a permissions plugin
that expands wildcards (such as `soulshale-perms`); otherwise grant the single nodes (and the root).

## Aliases

There is one alias: `/placeholderapi` for `/papi`. The subcommands have no aliases. PlaceholderAPI's `cmdparse`,
`register` and `ecloud` do not exist here (see [PLACEHOLDERAPI-COMPARISON.md](../PLACEHOLDERAPI-COMPARISON.md)).
A subcommand name that does not exist is answered by the host's own "unknown command" handling.

## Commands

### `/papi` and `/papi help [page]`

* Node: `soulshale-placeholders.command`. Console: sees every line. `page` is a whole number of 1 or more;
  a number above the last page shows the last page.
* Lists only the lines the sender may use, 8 per page (13 lines, so 2 pages for the console).
* Example output:

```
--- Placeholders commands (page 1/2) ---
/papi help [page] - Shows this help
/papi version - Shows the version
/papi list - Lists the placeholder namespaces
/papi info <expansion> - Shows an expansion and its placeholders
/papi parse <player|me|--null> <text> - Resolves placeholders and shows the result
/papi bcparse <player|me|--null> <text> - Resolves placeholders and broadcasts the result
/papi parserel <player> <player> <text> - Resolves relational placeholders for two players
/papi reload - Reloads the config and rebuilds config-defined expansions
```

* Message when the sender has no node at all: `You have no permission for any /papi command.` (German:
  `Du hast für keinen /papi-Befehl eine Berechtigung.`)

### `/papi version`

* Node: `soulshale-placeholders.version`. Console: works.
* Output: `Soulshale Placeholders 0.1.0 with 17 active expansion(s). Type /papi help for the commands.` The count
  is the number of enabled expansions.

### `/papi list`

* Node: `soulshale-placeholders.list`. Console: works.
* Lists the expansions of this plugin (identifier, version, owner and state) and the namespaces other plugins
  registered with the host (from the host's placeholder providers, without this plugin's own and without
  duplicates). At most 50 rows; the rest is summarised as `... and N more`.
* Example output:

```
--- 17 expansion(s) here, 2 from other plugins ---
changeoutput v0.1.0 (builtin, enabled)
custom v0.1.0 (builtin, enabled)
...
luckperms (plugin soulshale-perms)
perms (plugin soulshale-perms)
```

* States are `enabled` or `disabled`. When nothing is registered: `No placeholder namespace is registered.`
  (German: `Es ist kein Platzhalter-Namensraum registriert.`).

### `/papi info <expansion>`

* Node: `soulshale-placeholders.info`. Console: works. `expansion` is an identifier (case ignored); tab
  completion offers the identifiers.
* Shows author, version, description, owner, persistent (yes/no), state and the placeholders (at most 50, then
  `... and N more`). For a namespace of another plugin only the providing plugin is shown.
* Example output:

```
--- Expansion player ---
Author: soulshale
Version: 1.0.0
Description: The player the text is for: name, ping, game mode, position, world, locale, play times.
Owner: builtin
Persistent: yes
State: enabled
Placeholders (53):
 - %player_name%
 ...
... and 3 more
```

* Unknown identifier: `No expansion with the identifier <x> is registered.`

### `/papi parse <player|me|--null> <text>`

* Node: `soulshale-placeholders.parse`. Console: works; `me` is refused (see below).
* The target is the first word: a player name (online, case ignored), `me` (the sender, any letter case) or
  `--null` (parse without a player, exact spelling). Everything after the first word is the text. It is one
  greedy argument, so `%`, `{`, `}` and `*` are fine, and the text keeps its spaces. Both syntaxes are resolved
  (`%id_params%` and `{id_params}`).
* Output: a header line `Result for <target>:` (for `--null`: `Result for no player (--null):`), then the
  result as a second line. Results are never read as MiniMessage: they are sent as plain text, or with `&` codes
  rendered when `format.translate_colors` is on. A result over 2000 characters is cut and followed by
  `The result was cut after 2000 characters.`
* Example: `/papi parse me %player_name% is in %player_world%` prints

```
Result for me:
Steve is in World
```

* Tab completion: online names, `me`, `--null`, then `%<id>_` prefixes (at most 100 entries).

### `/papi bcparse <player|me|--null> <text>`

* Node: `soulshale-placeholders.bcparse`. Console: works; `me` is refused.
* Same parsing as `parse`, but the result is sent to every online player as the message, written to the server
  log (colour codes stripped) and answered with `Sent to <n> player(s).` (the number of players that received
  it). The cut message for a long result is shown as for `parse`.
* Tab completion offers `{<id>_` prefixes.

### `/papi parserel <player> <player> <text>`

* Node: `soulshale-placeholders.parserel`. Console: works with two names; `me` is refused.
* Both targets must be online players (name or `me`); `--null` is not allowed (it is looked up as a name and
  not found). Relational placeholders (`%rel_...%`) see both players.
* Output: `Result for <first> and <second>:` then the result. Example:
  `/papi parserel Steve Alex %rel_distance_1% blocks apart`

```
Result for Steve and Alex:
12.3 blocks apart
```

### `/papi reload`

* Node: `soulshale-placeholders.reload`. Console: works.
* Re-reads `config.toml`, applies the settings, rebuilds the config-defined expansions (`custom`), keeps the
  persistent ones, applies `[expansions] disabled` and restarts the refresh task with the new interval.
  `enable`, `disable`, `unregister` and `debug` changes from the session are reset.
* Output: `Reloaded: <n> expansion(s) registered.` Warnings (bad config entries, expansions that could not be
  registered) follow as `<n> warning(s):` and one ` - <text>` line each (at most 50, then `... and N more`).

### `/papi enable <expansion>` and `/papi disable <expansion>`

* Nodes: `soulshale-placeholders.enable`, `soulshale-placeholders.disable`. Console: works.
* `enable` switches an expansion on until the next reload or restart; `disable` switches it off (it answers
  nothing and its namespace leaves the host) until then. Use `[expansions] disabled` in the config to keep it
  off.
* Output: `Enabled <id> until the next reload or restart.` and `Disabled <id> until the next reload or restart.
  To keep it off, list it under [expansions] disabled in the config.`
* Unknown identifier (only this plugin's registry counts): `No expansion with the identifier <x> is registered.`

### `/papi unregister <expansion>`

* Node: `soulshale-placeholders.unregister`. Console: works.
* Removes an expansion from this plugin's registry until the next reload. Namespaces of other plugins cannot be
  removed (they are not in the registry: the unknown-identifier message appears).
* Output: `Removed <id> until the next reload or restart.`

### `/papi dump`

* Node: `soulshale-placeholders.dump`. Console: works.
* Prints a debug summary to the sender. Nothing is uploaded (unlike PlaceholderAPI's `dump`).
* Example output:

```
--- Soulshale Placeholders dump (nothing is uploaded) ---
Version: 0.1.0
Expansions: 17 (17)
Other providers: 2
luckperms (plugin soulshale-perms)
perms (plugin soulshale-perms)
Debug: off
Language: en
Colors in /papi parse: on
Maximum depth: 4
Refresh (ticks): 20
Disabled in config: none
```

`Expansions` shows registered and, in brackets, enabled.

### `/papi debug [on|off]`

* Node: `soulshale-placeholders.debug`. Console: works.
* Without an argument it toggles debug logging; `on` and `off` set it. Lasts until the next reload (the
  config's `general.debug` applies again afterwards). The switches of `enable` / `disable` stay.
* Output: `Debug is on until the next reload.` / `Debug is off until the next reload.`

## Error messages

| Message (English) | When | German |
|---|---|---|
| `No expansion with the identifier <x> is registered.` | `info`, `enable`, `disable`, `unregister` with an unknown identifier | `Keine Erweiterung mit dem Bezeichner <x> ist registriert.` |
| `The player <x> is not online.` | `parse`, `bcparse`, `parserel` with an unknown or offline name (also `--null` in `parserel`) | `Der Spieler <x> ist nicht online.` |
| `me means the sender, which is not a player here. Use a player name or --null.` | `me` from the console | `me steht für den Absender, der hier kein Spieler ist. Nutze einen Spielernamen oder --null.` |
| `Name a player, me or --null first.` | `parse` / `bcparse` without a target, `parserel` without two targets | `Nenne zuerst einen Spieler, me oder --null.` |
| `There is no text to parse. Put it after the player.` | A target but no text | `Es gibt keinen Text zum Auswerten. Schreibe ihn hinter den Spieler.` |
| `You have no permission for any /papi command.` | `help` for a sender with no node at all | `Du hast für keinen /papi-Befehl eine Berechtigung.` |

Two more messages exist in the code but are not used by any command today: a generic error line and `The
placeholder registry is not available.`

## Output and safety

* The text of `parse`, `bcparse` and `parserel` is one greedy argument. Output is cut at 2000 characters.
* Every user-supplied value inside a message (names, descriptions, placeholders) is escaped once; replies cannot
  contain tags from input. A `§` in an echoed argument is dropped and control characters become `?`.
  An echoed argument is shortened to 48 characters followed by `...`.
* `me` needs a player; the console gets a message that says so. `--null` parses without a player.
* Tab completion offers subcommands the sender may use, expansion identifiers, player names and, for `parse`,
  `%<id>_` (`{<id>_` for `bcparse`) prefixes, at most 100 entries; entries with white space are dropped.
* A subcommand without its node is hidden: no completion, no usage, no feedback.
